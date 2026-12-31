//! Updates, with an own server and an own key

use pocket_core::app::{App, Paths};
use pocket_core::updates::Updates;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// Answers like functions/releases, forever.
fn server(version: &'static str, keys: &minisign::KeyPair, signed: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let signature = minisign::sign(Some(&keys.pk), &keys.sk, &b"installer"[..], Some(signed), None).unwrap().to_string();
    let own = url.clone();
    std::thread::spawn(move || for stream in listener.incoming() {
        let (mut stream, mut request, mut part) = (stream.unwrap(), Vec::new(), [0; 1024]);
        while !request.windows(4).any(|end| end == b"\r\n\r\n") {
            let size = stream.read(&mut part).unwrap();
            request.extend(&part[..size]);
        }
        let body = match String::from_utf8_lossy(&request).split(' ').nth(1).unwrap() {
            "/" => serde_json::json!({"app": {"version": version}}).to_string(),
            "/download?asset=app" => serde_json::json!({"url": format!("{own}/file"), "signature": signature}).to_string(),
            _ => "installer".into(),
        };
        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    });
    url
}

type Installed = Arc<Mutex<Vec<(Vec<u8>, bool)>>>;

fn updates(server: &str, keys: &minisign::KeyPair) -> (Updates, Installed) {
    let installed = Installed::default();
    let own = installed.clone();
    (Updates::with(server, &keys.pk.to_base64(), "0.1.0", Box::new(move |data, hidden| {
        own.lock().unwrap().push((data.to_vec(), hidden));
        Ok(())
    })), installed)
}

#[test]
fn a_newer_version_is_installed() {
    let home = tempfile::tempdir().unwrap();
    let folder = |name: &str| home.path().join(name);
    let app = App::new(Paths { home: folder("home"), emulator: folder("x"), cores: folder("x"), games: folder("x"), install: false, find: Vec::new }, || {});
    let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();

    let (same, _) = updates(&server("0.1.0", &keys, "app 0.1.0"), &keys);
    app.look_for_update(&same).unwrap();
    assert!(app.view()["newer"].is_null());
    assert!(app.update(&same, true).is_err());

    let (good, installed) = updates(&server("0.1.1", &keys, "app 0.1.1"), &keys);
    app.look_for_update(&good).unwrap();
    assert_eq!(app.view()["newer"], "0.1.1");
    app.update(&good, true).unwrap();
    assert_eq!(*installed.lock().unwrap(), [(b"installer".to_vec(), true)]);

    // An old installer under a new number
    let (old, installed) = updates(&server("0.1.2", &keys, "app 0.1.1"), &keys);
    app.look_for_update(&old).unwrap();
    assert!(app.update(&old, true).is_err());
    assert!(installed.lock().unwrap().is_empty());
}

#[test]
fn it_goes_on_without_the_server() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("x");
    let app = App::new(Paths { home: path.clone(), emulator: path.clone(), cores: path.clone(), games: path, install: false, find: Vec::new }, || {});
    let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let (gone, _) = updates("http://127.0.0.1:1", &keys);
    assert!(app.look_for_update(&gone).is_err());
    assert!(app.view()["newer"].is_null());
    Updates::new("0.1.0", home.path()); // our own key is a good one
}
