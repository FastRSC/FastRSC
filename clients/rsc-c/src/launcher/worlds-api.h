#ifndef _H_WORLDS_API
#define _H_WORLDS_API

#include <stddef.h>

/*
 * The fastrsc launcher's local API, on the realm's game port of this machine
 * (127.0.0.1), the password the client logs in with, the launcher's machine
 * token, as a bearer token: the realm's worlds, and the world a login asks
 * for. Blocking, a few seconds at most.
 */

#define WORLDS_API_MAX 64

struct worlds_api_world {
    int number;
    int population;
    int full;
};

struct worlds_api_list {
    /* the world "default" picks now */
    int default_world;
    /* the asked-for character's world by its file: -1 none, 0 "default", else
     * its number */
    int current;
    int count;
    struct worlds_api_world worlds[WORLDS_API_MAX];
};

/* GET /worlds, with ?character= unless character is NULL: 0, or -1 with the
 * reason in error. */
int worlds_api_get(int port, const char *token, const char *character,
                   struct worlds_api_list *list, char *error,
                   size_t error_size);

/* On the login's game connection s, before any game bytes: POST /play,
 * upgraded to fastrsc-game, world a number or 0 for "default". 0 on 101, the
 * socket then the game's; else -1, the launcher's reason in error. */
int worlds_api_play(int s, int port, const char *token, int world, char *error,
                    size_t error_size);

#endif
