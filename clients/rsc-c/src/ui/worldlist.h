#ifndef WORLDLIST_H
#define WORLDLIST_H

#include "../mudclient.h"

void worldlist_new(mudclient *mud);
void worldlist_handle_mouse(mudclient *mud);
#ifdef WITH_LAUNCHER
/* The character the launcher started the client for (FASTRSC_CHARACTER,
 * trimmed); "" for none. */
const char *worldlist_started(void);
/* The login panel's Worlds button's label: the world chosen, if any. */
char *worldlist_label(void);
/* The panel filled from the launcher's API and shown; Back returns to back. */
void worldlist_open(mudclient *mud, LOGIN_STAGE back);
/* On the login's new game connection, the chosen world asked for: 0, or -1
 * with the login screen's status set. */
int worldlist_play(mudclient *mud);
#endif
#endif
