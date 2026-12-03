#ifndef _H_LAUNCHER
#define _H_LAUNCHER

#include <stddef.h>
#include <stdio.h>

#include "websocket.h"

/*
 * A login handed over by the fastrsc launcher: started with --launcher, the
 * client reads the world's address, the account's name and a login token from
 * its standard input, a key=value line each (address, account, token). The
 * address is a ws:// or wss:// URL, or tcp://host:port; the world's RSA key is
 * read from the world itself, from the configs it sends a custom client. The
 * client logs in at once with the token in the password's place, again after
 * a drop, and after a logout its login screen shows the account and logs in
 * with the token again. The token is kept in memory only.
 */

struct mudclient;

/* The launcher's lines read from in, and the world's key from the world: 0,
 * or -1 with the reason on stderr. */
int launcher_read(struct mudclient *mud, FILE *in);

/* Whether the client was started by the launcher with a login. */
int launcher_active(void);

/* Whether mud's server is the launcher's and reached without TLS: a literal
 * loopback address, resolved with AI_NUMERICHOST. */
int launcher_is_plain(struct mudclient *mud);

/* Whether mud's server is the launcher's WebSocket address. */
int launcher_is_websocket(struct mudclient *mud);

/* The launcher's WebSocket over fd, connected to mud's server. */
struct websocket *launcher_websocket(int fd, char *error, size_t error_size);

/* The launcher's login made, the first time only: 1 if it was made. */
int launcher_login_once(struct mudclient *mud);

/* The login screen, showing the account. */
void launcher_show_login(struct mudclient *mud);

/* The launcher's login: its account with its token. */
void launcher_login(struct mudclient *mud);

#endif
