#ifndef _H_WEBSOCKET
#define _H_WEBSOCKET

#include <stddef.h>

/*
 * A client WebSocket (RFC 6455) over a connected TCP socket, for the fastrsc
 * launcher's ws:// and wss:// addresses: each send is one binary message, and
 * the messages are read back as one stream of bytes, the game's bytes as over
 * TCP. wss:// is TLS from mbedTLS, its server's certificate verified against
 * the system's authorities: on Windows by CryptoAPI (its chain and SSL
 * policy), elsewhere against the system's bundle file. SSL_CERT_FILE, when
 * set, names a PEM file of authorities instead, on every system.
 */
struct websocket;

/* A TCP connection to host:port, non-blocking once made; -1 on failure. With
 * numeric, host must be an address written out: no name is looked up. */
int websocket_tcp_connect(const char *host, int port, int numeric, char *error,
                          size_t error_size);

/* The TLS (when tls) and the HTTP upgrade over fd, a non-blocking socket
 * connected to host:port; NULL on failure, with the reason in error. */
struct websocket *websocket_open(int fd, const char *host, int port,
                                 const char *path, int tls, char *error,
                                 size_t error_size);

/* As recv(2) on a non-blocking socket: the bytes read, 0 once the
 * connection has ended, -1 when none are waiting. */
int websocket_recv(struct websocket *ws, void *buffer, int length);

/* The bytes as one binary message: length, or -1 on failure. */
int websocket_send(struct websocket *ws, const void *buffer, int length);

/* Its state freed; the socket stays open for its owner to close. */
void websocket_free(struct websocket *ws);

/* Whether fd is ready to read (or write) within ms: 1, 0 on a timeout, -1. */
int websocket_wait(int fd, int write, int ms);

#endif
