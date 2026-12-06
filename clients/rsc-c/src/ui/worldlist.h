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
/* A command about to be sent, without its "::": a ::world, read as the
 * launcher reads it, makes the choice its world when the realm's list has it,
 * or Default; anything else changes nothing. */
void worldlist_command(mudclient *mud, const char *command);
/* The launcher's Play: a client it starts to play a character
 * (FASTRSC_AUTOLOGIN=1, the character FASTRSC_CHARACTER) logs in as it once,
 * from the existing-user screen with options.ini's password, at the login
 * screens' first input; 1 when it tried. The variables are read once. */
int worldlist_launch_login(mudclient *mud);
/* Whether the client logged in at its start for the launcher's Play, so never
 * logs in again on its own: a lost connection goes to the login screens. */
int worldlist_launched(void);
#endif
#endif
