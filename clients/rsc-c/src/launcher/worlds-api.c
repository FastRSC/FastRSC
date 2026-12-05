#include "worlds-api.h"

#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#define api_close closesocket
typedef SOCKET api_socket;
#define API_INVALID INVALID_SOCKET
#else
#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <sys/select.h>
#include <sys/time.h>
#include <unistd.h>
#define api_close close
typedef int api_socket;
#define API_INVALID (-1)
#endif

#define API_TIMEOUT_SECONDS 3
#define API_RESPONSE_MAX 65536

static void api_error(char *error, size_t error_size, const char *message) {
    snprintf(error, error_size, "%s", message);
}

/* The body of a chunked response, decoded in place: its length, or -1. */
static int api_dechunk(char *body, int length) {
    int in = 0;
    int out = 0;

    for (;;) {
        char *end = NULL;
        long size = strtol(body + in, &end, 16);
        char *line = strstr(body + in, "\r\n");

        if (end == body + in || line == NULL || size < 0) {
            return -1;
        }

        in = (int)(line - body) + 2;

        if (size == 0) {
            body[out] = '\0';
            return out;
        }

        if (in + size > length) {
            return -1;
        }

        memmove(body + out, body + in, size);
        out += size;
        in += size + 2;
    }
}

/* One request with Connection: close: the response's status, its body in
 * response, or -1. */
static int api_request(int port, const char *token, const char *method,
                       const char *path, const char *json, char *response,
                       size_t response_size, char *error, size_t error_size) {
#ifdef WIN32
    WSADATA wsa_data;

    if (WSAStartup(MAKEWORD(2, 2), &wsa_data) != 0) {
        api_error(error, error_size, "No sockets");
        return -1;
    }
#endif

    api_socket s = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);

    if (s == API_INVALID) {
        api_error(error, error_size, "No sockets");
        return -1;
    }

#ifdef WIN32
    DWORD timeout = API_TIMEOUT_SECONDS * 1000;
#else
    struct timeval timeout = {API_TIMEOUT_SECONDS, 0};
#endif

    setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, (const char *)&timeout,
               sizeof(timeout));
    setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, (const char *)&timeout,
               sizeof(timeout));

    struct sockaddr_in address = {0};
    address.sin_family = AF_INET;
    address.sin_port = htons(port);
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);

    if (connect(s, (struct sockaddr *)&address, sizeof(address)) != 0) {
        api_close(s);
        api_error(error, error_size, "No launcher");
        return -1;
    }

    char request[1024];
    int request_length;

    if (json != NULL) {
        request_length = snprintf(
            request, sizeof(request),
            "%s %s HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nAuthorization: Bearer "
            "%s\r\nAccept: application/json\r\nContent-Type: "
            "application/json\r\nContent-Length: %d\r\nConnection: "
            "close\r\n\r\n%s",
            method, path, port, token, (int)strlen(json), json);
    } else {
        request_length = snprintf(
            request, sizeof(request),
            "%s %s HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nAuthorization: Bearer "
            "%s\r\nAccept: application/json\r\nConnection: close\r\n\r\n",
            method, path, port, token);
    }

    if (request_length <= 0 || request_length >= (int)sizeof(request) ||
        send(s, request, request_length, 0) != request_length) {
        api_close(s);
        api_error(error, error_size, "No launcher");
        return -1;
    }

    char *buffer = malloc(API_RESPONSE_MAX + 1);

    if (buffer == NULL) {
        api_close(s);
        api_error(error, error_size, "Out of memory");
        return -1;
    }

    int length = 0;

    for (;;) {
        int n = recv(s, buffer + length, API_RESPONSE_MAX - length, 0);

        if (n <= 0) {
            break;
        }

        length += n;

        if (length == API_RESPONSE_MAX) {
            break;
        }
    }

    api_close(s);
    buffer[length] = '\0';

    int status = 0;
    char *body = strstr(buffer, "\r\n\r\n");

    if (sscanf(buffer, "HTTP/%*d.%*d %d", &status) != 1 || body == NULL) {
        free(buffer);
        api_error(error, error_size, "Not the launcher");
        return -1;
    }

    *body = '\0';
    body += 4;

    int body_length = length - (int)(body - buffer);

    for (char *c = buffer; *c != '\0'; c++) {
        *c = (char)tolower((unsigned char)*c);
    }

    if (strstr(buffer, "\r\ntransfer-encoding: chunked") != NULL) {
        body_length = api_dechunk(body, body_length);

        if (body_length < 0) {
            free(buffer);
            api_error(error, error_size, "Not the launcher");
            return -1;
        }
    }

    snprintf(response, response_size, "%.*s", body_length, body);
    free(buffer);

    if (status / 100 != 2) {
        snprintf(error, error_size, "HTTP %d", status);
        return -1;
    }

    return status;
}

/* The value after "key": in [start, end), NULL when there is none. */
static const char *api_value(const char *start, const char *end,
                             const char *key) {
    char quoted[32];
    snprintf(quoted, sizeof(quoted), "\"%s\"", key);
    size_t length = strlen(quoted);

    for (const char *p = start; p + length <= end; p++) {
        if (strncmp(p, quoted, length) != 0) {
            continue;
        }

        p += length;

        while (p < end && isspace((unsigned char)*p)) {
            p++;
        }

        if (p >= end || *p != ':') {
            return NULL;
        }

        p++;

        while (p < end && isspace((unsigned char)*p)) {
            p++;
        }

        return p < end ? p : NULL;
    }

    return NULL;
}

static int api_int(const char *start, const char *end, const char *key,
                   int *out) {
    const char *v = api_value(start, end, key);

    if (v == NULL || !(isdigit((unsigned char)*v) || *v == '-')) {
        return -1;
    }

    *out = atoi(v);
    return 0;
}

int worlds_api_get(int port, const char *token, const char *character,
                   struct worlds_api_list *list, char *error,
                   size_t error_size) {
    char body[API_RESPONSE_MAX];
    char path[128] = "/worlds";

    if (character != NULL) {
        size_t n = strlen(path);

        n += snprintf(path + n, sizeof(path) - n, "?character=");

        for (const char *c = character; *c != '\0' && n + 4 < sizeof(path);
             c++) {
            n += snprintf(path + n, sizeof(path) - n,
                          isalnum((unsigned char)*c) ? "%c" : "%%%02X",
                          (unsigned char)*c);
        }
    }

    if (api_request(port, token, "GET", path, NULL, body, sizeof(body), error,
                    error_size) < 0) {
        return -1;
    }

    const char *end = body + strlen(body);

    list->count = 0;
    list->current = -1;

    const char *current = api_value(body, end, "current");

    if (current != NULL && strncmp(current, "\"default\"", 9) == 0) {
        list->current = 0;
    } else if (current != NULL && isdigit((unsigned char)*current)) {
        list->current = atoi(current);
    }

    if (api_int(body, end, "default", &list->default_world) < 0) {
        api_error(error, error_size, "Bad answer");
        return -1;
    }

    const char *p = api_value(body, end, "worlds");

    if (p == NULL || *p != '[') {
        api_error(error, error_size, "Bad answer");
        return -1;
    }

    for (p++; p < end && *p != ']';) {
        const char *open = strchr(p, '{');
        const char *close = open == NULL ? NULL : strchr(open, '}');
        const char *array_end = strchr(p, ']');

        if (open == NULL || close == NULL ||
            (array_end != NULL && array_end < open)) {
            break;
        }

        if (list->count < WORLDS_API_MAX) {
            struct worlds_api_world *w = &list->worlds[list->count];
            const char *full = api_value(open, close, "full");

            if (api_int(open, close, "world", &w->number) < 0 ||
                api_int(open, close, "population", &w->population) < 0) {
                api_error(error, error_size, "Bad answer");
                return -1;
            }

            w->full = full != NULL && strncmp(full, "true", 4) == 0;
            list->count++;
        }

        p = close + 1;
    }

    return 0;
}

/* Until s is ready to read (or, with write, to write), API_TIMEOUT_SECONDS at
 * most: 0, or -1. */
static int api_wait(api_socket s, int write) {
    fd_set fds;
    FD_ZERO(&fds);
    FD_SET(s, &fds);

    struct timeval timeout = {API_TIMEOUT_SECONDS, 0};

    return select((int)s + 1, write ? NULL : &fds, write ? &fds : NULL, NULL,
                  &timeout) > 0
               ? 0
               : -1;
}

int worlds_api_play(int socket, int port, const char *token, int world,
                    char *error, size_t error_size) {
    api_socket s = (api_socket)socket;
    char json[64];

    if (world > 0) {
        snprintf(json, sizeof(json), "{\"world\":%d}", world);
    } else {
        snprintf(json, sizeof(json), "{\"world\":\"default\"}");
    }

    char request[1024];
    int length = snprintf(
        request, sizeof(request),
        "POST /play HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nAuthorization: Bearer "
        "%s\r\nConnection: Upgrade\r\nUpgrade: fastrsc-game\r\nContent-Type: "
        "application/json\r\nContent-Length: %d\r\n\r\n%s",
        port, token, (int)strlen(json), json);

    if (length <= 0 || length >= (int)sizeof(request)) {
        api_error(error, error_size, "No launcher");
        return -1;
    }

    for (int sent = 0; sent < length;) {
        if (api_wait(s, 1) < 0) {
            api_error(error, error_size, "No launcher");
            return -1;
        }

        int n = send(s, request + sent, length - sent, 0);

        if (n <= 0) {
            api_error(error, error_size, "No launcher");
            return -1;
        }

        sent += n;
    }

    /* a byte at a time, so nothing after the blank line, the game's first
     * bytes, is read here */
    char head[4096];
    int head_length = 0;

    while (head_length < 4 ||
           memcmp(head + head_length - 4, "\r\n\r\n", 4) != 0) {
        if (head_length == (int)sizeof(head) - 1 || api_wait(s, 0) < 0 ||
            recv(s, head + head_length, 1, 0) != 1) {
            api_error(error, error_size, "No answer");
            return -1;
        }

        head_length++;
    }

    head[head_length] = '\0';

    int status = 0;

    if (sscanf(head, "HTTP/%*d.%*d %d", &status) != 1) {
        api_error(error, error_size, "Not the launcher");
        return -1;
    }

    if (status == 101) {
        return 0;
    }

    snprintf(error, error_size, "HTTP %d", status);

    for (char *c = head; *c != '\0'; c++) {
        *c = (char)tolower((unsigned char)*c);
    }

    char *content_length = strstr(head, "\r\ncontent-length:");
    int body_length =
        content_length == NULL ? 0 : atoi(content_length + 17);
    char body[1024];

    if (body_length <= 0 || body_length >= (int)sizeof(body)) {
        return -1;
    }

    for (int got = 0; got < body_length;) {
        int n;

        if (api_wait(s, 0) < 0 ||
            (n = recv(s, body + got, body_length - got, 0)) <= 0) {
            return -1;
        }

        got += n;
    }

    body[body_length] = '\0';

    const char *v = api_value(body, body + body_length, "error");

    if (v != NULL && *v == '"') {
        const char *end = strchr(v + 1, '"');

        if (end != NULL && end > v + 1) {
            snprintf(error, error_size, "%.*s", (int)(end - v - 1), v + 1);
        }
    }

    return -1;
}
