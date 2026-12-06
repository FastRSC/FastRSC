#include "worldlist.h"
#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#ifdef EMSCRIPTEN
#define USE_WEBSOCKS 1
#else
#define USE_WEBSOCKS 0
#endif

struct server_type {
    char name[32];
    char host[64];
    int port;
    char rsa_exponent[512];
    char rsa_modulus[512];
};

static struct server_type list[256] = {0};

#ifdef WITH_LAUNCHER
/*
 * fastrsc's builds: worlds.cfg names the launcher's port, and the panel lists
 * the realm's worlds from its API (launcher/worlds-api.c), Default first. A
 * choice is asked for on the login's own connection (worlds_api_play); with
 * none the character's file at the launcher decides.
 */
#include "../launcher/worlds-api.h"

static struct worlds_api_list api_list;
/* the world a login asks for: -1 none, 0 Default, else its number */
static int api_chosen = -1;
/* the world Default goes to, as the launcher last named it: -1 while unknown */
static int api_default = -1;
static LOGIN_STAGE api_back = LOGIN_STAGE_WELCOME;

static void worldlist_relabel(mudclient *mud);
static void worldlist_load(mudclient *mud);
#endif

static void worldlist_set_defaults(void);
static void worldlist_read_presets(struct mudclient *mud);
static void worldlist_select(mudclient *, int);

static void worldlist_set_defaults(void) {
    strcpy(list[0].name, "OpenRSC_Preservation");
    strcpy(list[0].host, "game.openrsc.com");
    list[0].port = USE_WEBSOCKS ? 43496 : 43596; /* websockets */
    strcpy(list[0].rsa_exponent, "00010001");
    strcpy(list[0].rsa_modulus, "87cef754966ecb19806238d9fecf0f421e816976f74f365c86a584e51049794d41fefbdc5fed3a3ed3b7495ba24262bb7d1dd5d2ff9e306b5bbf5522a2e85b25");

    strcpy(list[1].name, "OpenRSC_Uranium");
    strcpy(list[1].host, "game.openrsc.com");
    list[1].port = USE_WEBSOCKS ? 43435 : 43235;
    strcpy(list[1].rsa_exponent, "00010001");
    strcpy(list[1].rsa_modulus, "87cef754966ecb19806238d9fecf0f421e816976f74f365c86a584e51049794d41fefbdc5fed3a3ed3b7495ba24262bb7d1dd5d2ff9e306b5bbf5522a2e85b25");

    strcpy(list[2].name, "Neat_F2P");
    strcpy(list[2].host, "192.3.118.9");
    list[2].port = USE_WEBSOCKS ? 43494 : 43594;
    strcpy(list[2].rsa_exponent, "00010001");
    strcpy(list[2].rsa_modulus, "86b03ac30518bdb3e508ca9660efc7738a73ee7dbedbcebf8c56d030a2bdae70503c60829b7fb5eceb529442234c21bce6d529c8da4fce870e83ceffc379e281");
}

static void worldlist_read_presets(struct mudclient *mud) {
    char path[PATH_MAX];
    int num = 0;

    panel_clear_list(mud->panel_login_worldlist, mud->control_list_worlds);

    get_config_path("worlds.cfg", path);

    FILE *file = fopen(path, "r");
    if (file == NULL) {
        worldlist_set_defaults();
        file = fopen(path, "w");
        if (file != NULL) {
            for (int i = 0; list[i].name[0] != '\0'; ++i) {
                fprintf(file, "%s %s %d %s %s\n",
                    list[i].name, list[i].host, list[i].port,
                    list[i].rsa_exponent, list[i].rsa_modulus);
            }
            fclose(file);
        }
        return;
    }
    for (;;) {
        int res = fscanf(file, "%30s %60s %d %500s %500s\n",
            list[num].name, list[num].host, &list[num].port,
            list[num].rsa_exponent, list[num].rsa_modulus);
        if (res <= 0) {
            break;
        }
        num++;
    }
    fclose(file);
}

void worldlist_new(mudclient *mud) {
    int is_compact = mud->surface->width < MUD_VANILLA_WIDTH ||
                     mud->surface->height < MUD_VANILLA_HEIGHT;

    int login_background_height = is_compact ? 125 : 200;

    int x = (is_compact ? MUD_MIN_WIDTH : MUD_VANILLA_WIDTH) / 2;
    int y = login_background_height + 18;

    mud->panel_login_worldlist = malloc(sizeof(Panel));
    assert(mud->panel_login_worldlist != NULL);
    panel_new(mud->panel_login_worldlist, mud->surface, 10);

    panel_add_text_centre(
        mud->panel_login_worldlist, x, y, "Select a world:", FONT_BOLD_12, 1);
    y += 12;

    int button_x = (is_compact ? MUD_MIN_WIDTH : MUD_VANILLA_WIDTH) - 36;

    int button_y =
        is_compact ? MUD_MIN_HEIGHT - 24 : MUD_VANILLA_HEIGHT - 32;

    panel_add_button_background(mud->panel_login_worldlist,
        button_x, button_y, 60, 20);
    panel_add_text_centre(mud->panel_login_worldlist, button_x, button_y,
                              "Back", FONT_BOLD_12, 0);

    mud->control_worldlist_button = panel_add_button(
        mud->panel_login_worldlist, button_x, button_y, 60, 20);

    mud->control_list_worlds = panel_add_text_list_interactive(
        mud->panel_login_worldlist, x - 150, y, 250, 170, FONT_REGULAR_11, 256, 1);
    worldlist_read_presets(mud);


    int world_count = 0;

    for (int i = 0; list[i].name[0] != '\0'; ++i) {
        world_count++;
        for (int j = 0; list[i].name[j] != '\0'; ++j) {
            if (list[i].name[j] == '_') {
                list[i].name[j] = ' ';
            }
        }
#ifndef WITH_LAUNCHER
        panel_add_list_entry(mud->panel_login_worldlist,
                             mud->control_list_worlds, i,
                             list[i].name);
#endif
    }

    if (mud->server[0] == '\0') {
        int world_id = mud->options->last_world;

        if (world_id >= 0 && world_id < world_count) {
            worldlist_select(mud, world_id);
        } else {
            printf("would have been %d\n", mud->options->last_world);
            worldlist_select(mud, 0);
        }
    }

#ifdef WITH_LAUNCHER
    worldlist_load(mud);
#endif
}

static void worldlist_select(mudclient *mud, int index) {
    strcpy(mud->server, list[index].host);
    strcpy(mud->rsa_exponent, list[index].rsa_exponent);
    strcpy(mud->rsa_modulus, list[index].rsa_modulus);
    printf("INFO: Changed world to %s\n", list[index].name);
    mud->port = list[index].port;
    mud->options->last_world = index;
    mud->panel_login_worldlist->control_activated[mud->control_list_worlds] = index;
}

#ifdef WITH_LAUNCHER
/* The world the next login goes to: the one chosen, or the one Default goes
 * to; "World" while it is unknown. */
char *worldlist_label(void) {
    static char label[24];
    int world = api_chosen == 0 ? api_default : api_chosen;

    if (world <= 0) {
        return "World";
    }

    snprintf(label, sizeof(label), "World (%d)", world);
    return label;
}

/* The welcome and login panels' Worlds buttons: the world chosen. */
static void worldlist_relabel(mudclient *mud) {
    panel_update_text(mud->panel_login_existing_user,
                      mud->control_login_worlds - 1, worldlist_label());

    if (mud->options->show_additional_options) {
        panel_update_text(mud->panel_login_welcome,
                          mud->control_welcome_worlds - 1, worldlist_label());
    }
}

static int launch_login_taken = 0;
static int launched = 0;

int worldlist_launch_login(mudclient *mud) {
    if (launch_login_taken) {
        return 0;
    }

    launch_login_taken = 1;

    const char *signal = getenv("FASTRSC_AUTOLOGIN");
    const char *name = worldlist_started();

    if (signal == NULL || strcmp(signal, "1") != 0 || name[0] == '\0' ||
        mud->options->password[0] == '\0') {
        return 0;
    }

    launched = 1;
    mud->login_screen = LOGIN_STAGE_EXISTING;

    panel_update_text(mud->panel_login_existing_user,
                      mud->control_login_username, (char *)name);

    snprintf(mud->login_username, sizeof(mud->login_username), "%s", name);
    snprintf(mud->login_pass, sizeof(mud->login_pass), "%s",
             mud->options->password);

    mudclient_login(mud, mud->login_username, mud->login_pass, 0);
    return 1;
}

int worldlist_launched(void) { return launched; }

const char *worldlist_started(void) {
    static char name[21];
    const char *env = getenv("FASTRSC_CHARACTER");
    size_t start = 0;
    size_t end = env == NULL ? 0 : strlen(env);

    while (start < end && isspace((unsigned char)env[start])) {
        start++;
    }

    while (end > start && isspace((unsigned char)env[end - 1])) {
        end--;
    }

    if (end - start >= sizeof(name)) {
        end = start + sizeof(name) - 1;
    }

    if (end > start) {
        memcpy(name, env + start, end - start);
    }

    name[end - start] = '\0';
    return name;
}

/*
 * Once, at the client's start: the choice the launcher's for the character
 * the client was started for (else the one options.ini names), its file's
 * world; none without one. The choice is the client's from then on, asked for
 * at every login of the session.
 */
static void worldlist_load(mudclient *mud) {
    static int loaded = 0;
    struct worlds_api_list started;
    const char *name = worldlist_started();
    char error[64];

    if (loaded) {
        return;
    }

    loaded = 1;

    if (name[0] == '\0') {
        name = mud->options->username;
    }

    if (name[0] == '\0' ||
        worlds_api_get(mud->port, mud->options->password,
                       name, &started, error,
                       sizeof(error)) < 0) {
        return;
    }

    api_default = started.default_world;

    if (started.current >= 0 && api_chosen < 0) {
        api_chosen = started.current;
    }

    worldlist_relabel(mud);
}

void worldlist_open(mudclient *mud, LOGIN_STAGE back) {
    char error[64];
    char entry[64];

    api_back = back;
    panel_clear_list(mud->panel_login_worldlist, mud->control_list_worlds);

    if (worlds_api_get(mud->port, mud->options->password, NULL, &api_list,
                       error, sizeof(error)) < 0) {
        api_list.count = -1;
        api_default = -1;
        snprintf(entry, sizeof(entry), "@red@%s", error);
        panel_add_list_entry(mud->panel_login_worldlist,
                             mud->control_list_worlds, 0, entry);
    } else {
        api_default = api_list.default_world;
        snprintf(entry, sizeof(entry), "%sDefault (%d)",
                 api_chosen == 0 ? "@gre@" : "", api_list.default_world);
        panel_add_list_entry(mud->panel_login_worldlist,
                             mud->control_list_worlds, 0, entry);

        for (int i = 0; i < api_list.count; i++) {
            struct worlds_api_world *w = &api_list.worlds[i];

            snprintf(entry, sizeof(entry), "%sWorld %d  %d%s",
                     api_chosen == w->number ? "@gre@" : "", w->number,
                     w->population, w->full ? " @red@full" : "");
            panel_add_list_entry(mud->panel_login_worldlist,
                                 mud->control_list_worlds, i + 1, entry);
        }
    }

    worldlist_relabel(mud);
    mud->login_screen = LOGIN_STAGE_WORLD;
}

int worldlist_play(mudclient *mud) {
    char error[64];

    if (api_chosen < 0) {
        return 0;
    }

    if (worlds_api_play(mud->packet_stream->socket, mud->port, mud->password,
                        api_chosen, error, sizeof(error)) < 0) {
        mudclient_show_login_screen_status(mud, "The world was refused", error);
        return -1;
    }

    return 0;
}

/* A command as sent, without its "::", read as the launcher reads ::world
 * (docs/launcher-tunnel.md §4.1): its first word "world" in any case, then
 * "default", 0, or a number, that number; -1 for anything else. */
static int worldlist_world_command(const char *command) {
    const char *space = strchr(command, ' ');
    size_t start = 0;
    size_t end = space == NULL ? strlen(command) : (size_t)(space - command);

    if (space != NULL) {
        /* the first word trimmed, as Java's trim() */
        while (start < end && (unsigned char)command[start] <= ' ') {
            start++;
        }

        while (end > start && (unsigned char)command[end - 1] <= ' ') {
            end--;
        }
    }

    if (end - start != 5 || strncasecmp(command + start, "world", 5) != 0) {
        return -1;
    }

    if (space == NULL) {
        return -1;
    }

    const char *rest = space + 1;
    size_t length = strlen(rest);

    while (length > 0 && (unsigned char)*rest <= ' ') {
        rest++;
        length--;
    }

    while (length > 0 && (unsigned char)rest[length - 1] <= ' ') {
        length--;
    }

    if (length == 7 && strncasecmp(rest, "default", 7) == 0) {
        return 0;
    }

    if (length < 1 || length > 9) {
        return -1;
    }

    int number = 0;

    for (size_t i = 0; i < length; i++) {
        if (rest[i] < '0' || rest[i] > '9') {
            return -1;
        }

        number = number * 10 + (rest[i] - '0');
    }

    return number > 0 ? number : -1;
}

void worldlist_command(mudclient *mud, const char *command) {
    struct worlds_api_list fetched;
    char error[64];
    int world = worldlist_world_command(command);

    if (world < 0 ||
        worlds_api_get(mud->port, mud->options->password, NULL, &fetched,
                       error, sizeof(error)) < 0) {
        return;
    }

    api_default = fetched.default_world;
    int listed = world == 0;

    for (int i = 0; i < fetched.count; i++) {
        listed |= fetched.worlds[i].number == world;
    }

    if (listed) {
        api_chosen = world;
    }

    worldlist_relabel(mud);
}
#endif

void worldlist_handle_mouse(mudclient *mud) {
    panel_handle_mouse(mud->panel_login_worldlist, mud->mouse_x,
                           mud->mouse_y, mud->last_mouse_button_down,
                           mud->mouse_button_down, mud->mouse_scroll_delta);
    if (panel_is_clicked(mud->panel_login_worldlist,
                         mud->control_list_worlds)) {
        int world_index =
            mud->panel_login_worldlist
                ->control_list_entry_mouse_over[mud->control_list_worlds];
#ifdef WITH_LAUNCHER
        if (world_index >= 0 && world_index <= api_list.count) {
            api_chosen =
                world_index == 0 ? 0 : api_list.worlds[world_index - 1].number;
            worldlist_relabel(mud);
            mud->login_screen = api_back;
        }
#else
        if (world_index >= 0) {
            worldlist_select(mud, world_index);
        }
#endif
    } else if (panel_is_clicked(mud->panel_login_worldlist,
                               mud->control_worldlist_button)) {
#ifdef WITH_LAUNCHER
        mud->login_screen = api_back;
#else
        mud->login_screen = 0;
#endif
    }
}
