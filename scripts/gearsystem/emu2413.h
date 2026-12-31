/* Takes the place of src/audio/emu2413 in Gearsystem. The FM chip there comes from Genesis Plus GX and must not be used commercially.
   Here there is no FM chip, as in most Master Systems. Games then use the normal sound. Part of Gnome Pocket, GPL-3.0-or-later. */
#ifndef GNOMEPOCKET_NO_FM_H
#define GNOMEPOCKET_NO_FM_H

typedef struct {
    unsigned char address;
} YM2413_OPLL;

#ifdef __cplusplus
extern "C" {
#endif

void YM2413Init(void);
void YM2413ResetChip(void);
int YM2413Update(void);
void YM2413Write(unsigned int port, unsigned int value);
unsigned int YM2413Read(void);
unsigned char *YM2413GetContextPtr(void);
unsigned int YM2413GetContextSize(void);
void YM2413ValidateContext(void);

#ifdef __cplusplus
}
#endif

#endif
