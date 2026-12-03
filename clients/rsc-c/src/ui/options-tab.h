#ifndef _H_OPTIONS_TAB
#define _H_OPTIONS_TAB

#include "../client-opcodes.h"
#include "../colours.h"
#include "../mudclient.h"
#include "../packet-stream.h"
#include "../surface.h"
#include "confirm.h"

#define OPTIONS_WIDTH 196
#define OPTIONS_LINE_BREAK 15

void mudclient_send_privacy_settings(mudclient *mud, int chat, int private_chat,
                                     int trade, int duel);
void mudclient_draw_ui_tab_options(mudclient *mud, int no_menus);

#endif
