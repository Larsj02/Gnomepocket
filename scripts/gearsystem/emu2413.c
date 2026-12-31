/* No FM chip, see emu2413.h. */
#include "emu2413.h"

static YM2413_OPLL chip;

void YM2413Init(void) {}
void YM2413ResetChip(void) {}
int YM2413Update(void) { return 0; }
void YM2413Write(unsigned int port, unsigned int value) { (void)port; (void)value; }
unsigned int YM2413Read(void) { return 0xFF; }
unsigned char *YM2413GetContextPtr(void) { return (unsigned char *)&chip; }
unsigned int YM2413GetContextSize(void) { return sizeof(chip); }
void YM2413ValidateContext(void) {}
