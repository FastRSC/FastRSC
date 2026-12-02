#include "websocket.h"

#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#include <wincrypt.h>
#else
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <sys/types.h>
#include <unistd.h>
#endif

#include <mbedtls/base64.h>
#include <mbedtls/ctr_drbg.h>
#include <mbedtls/entropy.h>
#include <mbedtls/error.h>
#include <mbedtls/net_sockets.h>
#include <mbedtls/sha1.h>
#include <mbedtls/ssl.h>
#include <mbedtls/x509_crt.h>
#include <psa/crypto.h>

#define WEBSOCKET_TIMEOUT_MS 10000

/* The server's frames are at most its HttpObjectAggregator's 65536 bytes. */
#define WEBSOCKET_MAX_FRAME (1 << 20)

#define WEBSOCKET_GUID "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"

struct websocket {
    int fd;
    int tls;
    char host[256];
    int ended;
    mbedtls_ssl_context ssl;
    mbedtls_ssl_config conf;
    /* bytes read that are not yet a whole frame */
    unsigned char *in;
    size_t in_length;
    size_t in_capacity;
    /* the messages' bytes not yet taken */
    unsigned char *data;
    size_t data_offset;
    size_t data_length;
    size_t data_capacity;
};

static int random_ready;
static mbedtls_entropy_context entropy;
static mbedtls_ctr_drbg_context ctr_drbg;

static int authorities_loaded;
static mbedtls_x509_crt authorities;

#ifdef _WIN32
static int would_block(void) { return WSAGetLastError() == WSAEWOULDBLOCK; }
#else
static int would_block(void) {
    return errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR ||
           errno == EINPROGRESS;
}
#endif

static int send_flags(void) {
#ifdef MSG_NOSIGNAL
    return MSG_NOSIGNAL;
#else
    return 0;
#endif
}

static int random_init(void) {
    if (random_ready) {
        return 0;
    }

    if (psa_crypto_init() != PSA_SUCCESS) {
        return -1;
    }

    mbedtls_entropy_init(&entropy);
    mbedtls_ctr_drbg_init(&ctr_drbg);

    const char *personal = "rsc-c websocket";

    if (mbedtls_ctr_drbg_seed(&ctr_drbg, mbedtls_entropy_func, &entropy,
                              (const unsigned char *)personal,
                              strlen(personal)) != 0) {
        return -1;
    }

    random_ready = 1;
    return 0;
}

static const char *cert_file(void) {
    const char *file = getenv("SSL_CERT_FILE");
    return file != NULL && file[0] != '\0' ? file : NULL;
}

#ifdef _WIN32
/*
 * Whether Windows trusts chain, the certificates the server sent (its own
 * first), for a TLS server named host: CryptoAPI builds the chain to a root of
 * the system's, fetching one it has not cached as Windows does, and applies
 * its SSL policy, the name included.
 */
static int windows_trusts(const mbedtls_x509_crt *chain, const char *host) {
    int trusted = 0;
    PCCERT_CONTEXT leaf = NULL;
    PCCERT_CHAIN_CONTEXT built = NULL;
    wchar_t name[256];
    HCERTSTORE sent = CertOpenStore(CERT_STORE_PROV_MEMORY, 0, 0, 0, NULL);

    if (sent == NULL) {
        return 0;
    }

    for (const mbedtls_x509_crt *c = chain; c != NULL && c->raw.len > 0;
         c = c->next) {
        if (!CertAddEncodedCertificateToStore(
                sent, X509_ASN_ENCODING | PKCS_7_ASN_ENCODING, c->raw.p,
                (DWORD)c->raw.len, CERT_STORE_ADD_ALWAYS,
                c == chain ? &leaf : NULL)) {
            goto done;
        }
    }

    if (leaf == NULL ||
        MultiByteToWideChar(CP_UTF8, 0, host, -1, name, 256) == 0) {
        goto done;
    }

    LPSTR usage[] = {szOID_PKIX_KP_SERVER_AUTH};
    CERT_CHAIN_PARA chain_para = {0};
    chain_para.cbSize = sizeof(chain_para);
    chain_para.RequestedUsage.dwType = USAGE_MATCH_TYPE_AND;
    chain_para.RequestedUsage.Usage.cUsageIdentifier = 1;
    chain_para.RequestedUsage.Usage.rgpszUsageIdentifier = usage;

    if (!CertGetCertificateChain(NULL, leaf, NULL, sent, &chain_para, 0, NULL,
                                 &built)) {
        goto done;
    }

    SSL_EXTRA_CERT_CHAIN_POLICY_PARA ssl = {0};
    ssl.cbSize = sizeof(ssl);
    ssl.dwAuthType = AUTHTYPE_SERVER;
    ssl.pwszServerName = name;

    CERT_CHAIN_POLICY_PARA policy = {0};
    policy.cbSize = sizeof(policy);
    policy.pvExtraPolicyPara = &ssl;

    CERT_CHAIN_POLICY_STATUS status = {0};
    status.cbSize = sizeof(status);

    trusted = CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, built,
                                               &policy, &status) &&
              status.dwError == 0;

done:
    if (built != NULL) {
        CertFreeCertificateChain(built);
    }

    if (leaf != NULL) {
        CertFreeCertificateContext(leaf);
    }

    CertCloseStore(sent, 0);
    return trusted;
}

/* mbedTLS's verdict on each certificate replaced by Windows' on the whole
 * chain, given at the server's own (depth 0, the last called). */
static int verify_with_windows(void *context, mbedtls_x509_crt *crt, int depth,
                               uint32_t *flags) {
    struct websocket *ws = context;

    if (depth > 0) {
        *flags = 0;
    } else {
        *flags = windows_trusts(crt, ws->host)
                     ? 0
                     : MBEDTLS_X509_BADCERT_NOT_TRUSTED;
    }

    return 0;
}
#endif

static int load_authorities(void) {
    if (authorities_loaded != 0) {
        return authorities_loaded > 0 ? 0 : -1;
    }

    mbedtls_x509_crt_init(&authorities);

    const char *file = cert_file();

    if (file != NULL) {
        (void)mbedtls_x509_crt_parse_file(&authorities, file);
    } else {
#ifdef _WIN32
        /* none: verify_with_windows decides */
        authorities_loaded = 1;
        return 0;
#else
        /* Debian and Arch, Fedora, openSUSE, Fedora's extracted bundle,
         * Alpine and macOS */
        static const char *bundles[] = {
            "/etc/ssl/certs/ca-certificates.crt",
            "/etc/pki/tls/certs/ca-bundle.crt",
            "/etc/ssl/ca-bundle.pem",
            "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
            "/etc/ssl/cert.pem",
            NULL};

        for (int i = 0; bundles[i] != NULL; i++) {
            if (mbedtls_x509_crt_parse_file(&authorities, bundles[i]) >= 0 &&
                authorities.raw.len > 0) {
                break;
            }
        }
#endif
    }

    authorities_loaded = authorities.raw.len > 0 ? 1 : -1;
    return authorities_loaded > 0 ? 0 : -1;
}

int websocket_wait(int fd, int write, int ms) {
    fd_set set;
    FD_ZERO(&set);
    FD_SET(fd, &set);

    struct timeval timeout = {0};
    timeout.tv_sec = ms / 1000;
    timeout.tv_usec = (ms % 1000) * 1000;

    int ret = select(fd + 1, write ? NULL : &set, write ? &set : NULL, NULL,
                     &timeout);

    return ret > 0 ? 1 : ret;
}

static void close_socket(int fd) {
#ifdef _WIN32
    closesocket(fd);
#else
    close(fd);
#endif
}

int websocket_tcp_connect(const char *host, int port, int numeric, char *error,
                          size_t error_size) {
    struct addrinfo hints = {0};
    struct addrinfo *result = NULL;
    char service[16];

    hints.ai_family = AF_INET;
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_protocol = IPPROTO_TCP;
    hints.ai_flags = numeric ? AI_NUMERICHOST : 0;
    snprintf(service, sizeof(service), "%d", port);

    int status = getaddrinfo(host, service, &hints, &result);

    if (status != 0 || result == NULL) {
        snprintf(error, error_size, "%s: %s", host, gai_strerror(status));
        return -1;
    }

    int fd = (int)socket(AF_INET, SOCK_STREAM, 0);

    if (fd < 0) {
        snprintf(error, error_size, "socket: %s", strerror(errno));
        freeaddrinfo(result);
        return -1;
    }

#ifdef _WIN32
    u_long set = 1;
    ioctlsocket(fd, FIONBIO, &set);
#else
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
#endif

    int nodelay = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, (const char *)&nodelay,
               sizeof(nodelay));

    int ret = connect(fd, result->ai_addr, (int)result->ai_addrlen);
    freeaddrinfo(result);

    if (ret < 0 && would_block()) {
        if (websocket_wait(fd, 1, 5000) <= 0) {
            snprintf(error, error_size, "%s:%d: no connection", host, port);
            close_socket(fd);
            return -1;
        }

        int so_error = 0;
        socklen_t length = sizeof(so_error);
        getsockopt(fd, SOL_SOCKET, SO_ERROR, (char *)&so_error, &length);
        ret = so_error == 0 ? 0 : -1;
    }

    if (ret < 0) {
        snprintf(error, error_size, "%s:%d: connection refused", host, port);
        close_socket(fd);
        return -1;
    }

    return fd;
}

static int bio_send(void *context, const unsigned char *buffer,
                    size_t length) {
    int fd = *(int *)context;
    int sent = send(fd, (const char *)buffer, (int)length, send_flags());

    if (sent < 0) {
        return would_block() ? MBEDTLS_ERR_SSL_WANT_WRITE
                             : MBEDTLS_ERR_NET_SEND_FAILED;
    }

    return sent;
}

static int bio_recv(void *context, unsigned char *buffer, size_t length) {
    int fd = *(int *)context;
    int read = recv(fd, (char *)buffer, (int)length, 0);

    if (read < 0) {
        return would_block() ? MBEDTLS_ERR_SSL_WANT_READ
                             : MBEDTLS_ERR_NET_RECV_FAILED;
    }

    return read;
}

/* The connection's bytes: the number read, 0 at its end, -1 when none are
 * waiting, -2 on failure. */
static int raw_recv(struct websocket *ws, unsigned char *buffer,
                    size_t length) {
    if (ws->tls) {
        int read = mbedtls_ssl_read(&ws->ssl, buffer, length);

        if (read > 0) {
            return read;
        }

        if (read == 0 || read == MBEDTLS_ERR_SSL_PEER_CLOSE_NOTIFY) {
            return 0;
        }

        if (read == MBEDTLS_ERR_SSL_WANT_READ ||
            read == MBEDTLS_ERR_SSL_WANT_WRITE ||
            read == MBEDTLS_ERR_SSL_RECEIVED_NEW_SESSION_TICKET) {
            return -1;
        }

        return -2;
    }

    int read = recv(ws->fd, (char *)buffer, (int)length, 0);

    if (read >= 0) {
        return read;
    }

    return would_block() ? -1 : -2;
}

static int raw_send(struct websocket *ws, const unsigned char *buffer,
                    size_t length) {
    size_t sent = 0;

    while (sent < length) {
        int ret;
        int wait_write = 1;

        if (ws->tls) {
            ret = mbedtls_ssl_write(&ws->ssl, buffer + sent, length - sent);

            if (ret == MBEDTLS_ERR_SSL_WANT_READ) {
                wait_write = 0;
                ret = -1;
            } else if (ret == MBEDTLS_ERR_SSL_WANT_WRITE) {
                ret = -1;
            } else if (ret < 0) {
                return -1;
            }
        } else {
            ret = send(ws->fd, (const char *)buffer + sent,
                       (int)(length - sent), send_flags());

            if (ret < 0 && !would_block()) {
                return -1;
            }
        }

        if (ret < 0) {
            if (websocket_wait(ws->fd, wait_write, WEBSOCKET_TIMEOUT_MS) <= 0) {
                return -1;
            }

            continue;
        }

        sent += ret;
    }

    return 0;
}

static int reserve(unsigned char **buffer, size_t *capacity, size_t needed) {
    if (*capacity >= needed) {
        return 0;
    }

    size_t grown = *capacity == 0 ? 8192 : *capacity;

    while (grown < needed) {
        grown *= 2;
    }

    unsigned char *bigger = realloc(*buffer, grown);

    if (bigger == NULL) {
        return -1;
    }

    *buffer = bigger;
    *capacity = grown;
    return 0;
}

static int send_frame(struct websocket *ws, int opcode,
                      const unsigned char *payload, size_t length) {
    unsigned char header[14];
    size_t header_length = 2;

    header[0] = 0x80 | opcode;

    if (length < 126) {
        header[1] = 0x80 | (unsigned char)length;
    } else if (length < 65536) {
        header[1] = 0x80 | 126;
        header[2] = (unsigned char)(length >> 8);
        header[3] = (unsigned char)length;
        header_length = 4;
    } else {
        header[1] = 0x80 | 127;

        for (int i = 0; i < 8; i++) {
            header[2 + i] = (unsigned char)((uint64_t)length >> (56 - 8 * i));
        }

        header_length = 10;
    }

    unsigned char *mask = header + header_length;

    if (mbedtls_ctr_drbg_random(&ctr_drbg, mask, 4) != 0) {
        return -1;
    }

    header_length += 4;

    unsigned char *frame = malloc(header_length + length);

    if (frame == NULL) {
        return -1;
    }

    memcpy(frame, header, header_length);

    for (size_t i = 0; i < length; i++) {
        frame[header_length + i] = payload[i] ^ mask[i & 3];
    }

    int ret = raw_send(ws, frame, header_length + length);
    free(frame);
    return ret;
}

/* The whole frames in ws->in taken: 0, or -1 on a frame no server sends. */
static int take_frames(struct websocket *ws) {
    while (ws->in_length >= 2) {
        unsigned char *frame = ws->in;
        int opcode = frame[0] & 0x0f;
        int masked = frame[1] & 0x80;
        uint64_t length = frame[1] & 0x7f;
        size_t header_length = 2;

        if (length == 126) {
            if (ws->in_length < 4) {
                return 0;
            }

            length = ((uint64_t)frame[2] << 8) | frame[3];
            header_length = 4;
        } else if (length == 127) {
            if (ws->in_length < 10) {
                return 0;
            }

            length = 0;

            for (int i = 0; i < 8; i++) {
                length = (length << 8) | frame[2 + i];
            }

            header_length = 10;
        }

        if (masked) {
            header_length += 4;
        }

        if (length > WEBSOCKET_MAX_FRAME) {
            return -1;
        }

        if (ws->in_length < header_length + length) {
            return 0;
        }

        unsigned char *payload = frame + header_length;

        if (masked) {
            for (size_t i = 0; i < length; i++) {
                payload[i] ^= frame[header_length - 4 + (i & 3)];
            }
        }

        switch (opcode) {
        case 0x0: /* continuation */
        case 0x2: /* binary */
            if (ws->data_length == 0) {
                ws->data_offset = 0;
            }

            if (reserve(&ws->data, &ws->data_capacity,
                        ws->data_offset + ws->data_length + length) < 0) {
                return -1;
            }

            memcpy(ws->data + ws->data_offset + ws->data_length, payload,
                   length);
            ws->data_length += length;
            break;
        case 0x8: /* close */
            ws->ended = 1;
            break;
        case 0x9: /* ping */
            if (send_frame(ws, 0xa, payload, length) < 0) {
                return -1;
            }
            break;
        case 0xa: /* pong */
            break;
        default:
            return -1;
        }

        size_t used = header_length + length;
        memmove(ws->in, ws->in + used, ws->in_length - used);
        ws->in_length -= used;
    }

    return 0;
}

/* The bytes waiting read and their frames taken: 0, or -1 once the
 * connection has ended or failed. */
static int pull(struct websocket *ws) {
    while (!ws->ended) {
        if (reserve(&ws->in, &ws->in_capacity, ws->in_length + 8192) < 0) {
            ws->ended = 1;
            break;
        }

        int read = raw_recv(ws, ws->in + ws->in_length,
                            ws->in_capacity - ws->in_length);

        if (read == -1) {
            return 0;
        }

        if (read <= 0) {
            ws->ended = 1;
            break;
        }

        ws->in_length += read;

        if (take_frames(ws) < 0) {
            ws->ended = 1;
        }
    }

    return -1;
}

int websocket_recv(struct websocket *ws, void *buffer, int length) {
    if (ws->data_length == 0) {
        pull(ws);
    }

    if (ws->data_length > 0) {
        size_t copied =
            (size_t)length < ws->data_length ? (size_t)length : ws->data_length;

        memcpy(buffer, ws->data + ws->data_offset, copied);
        ws->data_offset += copied;
        ws->data_length -= copied;
        return (int)copied;
    }

    return ws->ended ? 0 : -1;
}

int websocket_send(struct websocket *ws, const void *buffer, int length) {
    if (ws->ended || send_frame(ws, 0x2, buffer, length) < 0) {
        return -1;
    }

    return length;
}

static int tls_start(struct websocket *ws, const char *host, char *error,
                     size_t error_size) {
    if (load_authorities() < 0) {
        snprintf(error, error_size, "no certificate authorities found");
        return -1;
    }

    snprintf(ws->host, sizeof(ws->host), "%s", host);

    mbedtls_ssl_init(&ws->ssl);
    mbedtls_ssl_config_init(&ws->conf);
    ws->tls = 1;

    int ret = mbedtls_ssl_config_defaults(&ws->conf, MBEDTLS_SSL_IS_CLIENT,
                                          MBEDTLS_SSL_TRANSPORT_STREAM,
                                          MBEDTLS_SSL_PRESET_DEFAULT);

    if (ret == 0) {
        mbedtls_ssl_conf_authmode(&ws->conf, MBEDTLS_SSL_VERIFY_REQUIRED);
        mbedtls_ssl_conf_ca_chain(&ws->conf, &authorities, NULL);
#ifdef _WIN32
        if (cert_file() == NULL) {
            mbedtls_ssl_conf_verify(&ws->conf, verify_with_windows, ws);
        }
#endif
        mbedtls_ssl_conf_rng(&ws->conf, mbedtls_ctr_drbg_random, &ctr_drbg);
        ret = mbedtls_ssl_setup(&ws->ssl, &ws->conf);
    }

    if (ret == 0) {
        ret = mbedtls_ssl_set_hostname(&ws->ssl, host);
    }

    if (ret == 0) {
        mbedtls_ssl_set_bio(&ws->ssl, &ws->fd, bio_send, bio_recv, NULL);

        while ((ret = mbedtls_ssl_handshake(&ws->ssl)) != 0) {
            if (ret != MBEDTLS_ERR_SSL_WANT_READ &&
                ret != MBEDTLS_ERR_SSL_WANT_WRITE) {
                break;
            }

            if (websocket_wait(ws->fd, ret == MBEDTLS_ERR_SSL_WANT_WRITE,
                               WEBSOCKET_TIMEOUT_MS) <= 0) {
                snprintf(error, error_size, "%s: TLS timed out", host);
                return -1;
            }
        }
    }

    if (ret != 0) {
        char reason[128];
        mbedtls_strerror(ret, reason, sizeof(reason));
        snprintf(error, error_size, "%s: TLS: %s", host, reason);
        return -1;
    }

    return 0;
}

/* The value of the response's header name, its case ignored, into value. */
static int header_value(const char *response, const char *name, char *value,
                        size_t value_size) {
    size_t name_length = strlen(name);
    const char *line = strstr(response, "\r\n");

    while (line != NULL && line[2] != '\r') {
        line += 2;

        int match = 1;

        for (size_t i = 0; i < name_length; i++) {
            char a = line[i];
            char b = name[i];

            if (a >= 'A' && a <= 'Z') {
                a += 'a' - 'A';
            }

            if (b >= 'A' && b <= 'Z') {
                b += 'a' - 'A';
            }

            if (a == '\0' || a != b) {
                match = 0;
                break;
            }
        }

        if (match && line[name_length] == ':') {
            const char *start = line + name_length + 1;

            while (*start == ' ' || *start == '\t') {
                start++;
            }

            const char *end = strstr(start, "\r\n");
            size_t length = end == NULL ? strlen(start) : (size_t)(end - start);

            while (length > 0 &&
                   (start[length - 1] == ' ' || start[length - 1] == '\t')) {
                length--;
            }

            if (length >= value_size) {
                return -1;
            }

            memcpy(value, start, length);
            value[length] = '\0';
            return 0;
        }

        line = strstr(line, "\r\n");
    }

    return -1;
}

static int upgrade(struct websocket *ws, const char *host, int port,
                   const char *path, char *error, size_t error_size) {
    unsigned char nonce[16];
    unsigned char key[32];
    size_t key_length = 0;

    if (mbedtls_ctr_drbg_random(&ctr_drbg, nonce, sizeof(nonce)) != 0 ||
        mbedtls_base64_encode(key, sizeof(key) - 1, &key_length, nonce,
                              sizeof(nonce)) != 0) {
        snprintf(error, error_size, "no random bytes");
        return -1;
    }

    key[key_length] = '\0';

    char host_header[96];

    if (port == (ws->tls ? 443 : 80)) {
        snprintf(host_header, sizeof(host_header), "%s", host);
    } else {
        snprintf(host_header, sizeof(host_header), "%s:%d", host, port);
    }

    char request[512];
    int request_length =
        snprintf(request, sizeof(request),
                 "GET %s HTTP/1.1\r\n"
                 "Host: %s\r\n"
                 "Upgrade: websocket\r\n"
                 "Connection: Upgrade\r\n"
                 "Sec-WebSocket-Key: %s\r\n"
                 "Sec-WebSocket-Version: 13\r\n"
                 "Sec-WebSocket-Protocol: binary\r\n"
                 "\r\n",
                 path, host_header, key);

    if (request_length <= 0 || (size_t)request_length >= sizeof(request) ||
        raw_send(ws, (unsigned char *)request, request_length) < 0) {
        snprintf(error, error_size, "%s: the upgrade could not be sent", host);
        return -1;
    }

    char response[4096];
    size_t response_length = 0;
    char *end = NULL;

    while (end == NULL) {
        if (response_length >= sizeof(response) - 1) {
            snprintf(error, error_size, "%s: the upgrade's answer is too long",
                     host);
            return -1;
        }

        int read = raw_recv(ws, (unsigned char *)response + response_length,
                            sizeof(response) - 1 - response_length);

        if (read == -1) {
            if (websocket_wait(ws->fd, 0, WEBSOCKET_TIMEOUT_MS) <= 0) {
                snprintf(error, error_size, "%s: no answer to the upgrade",
                         host);
                return -1;
            }

            continue;
        }

        if (read <= 0) {
            snprintf(error, error_size, "%s: closed during the upgrade", host);
            return -1;
        }

        response_length += read;
        response[response_length] = '\0';
        end = strstr(response, "\r\n\r\n");
    }

    /* the bytes after the headers are the first frames */
    size_t header_length = (size_t)(end - response) + 4;
    size_t rest = response_length - header_length;

    if (rest > 0) {
        if (reserve(&ws->in, &ws->in_capacity, rest) < 0) {
            return -1;
        }

        memcpy(ws->in, response + header_length, rest);
        ws->in_length = rest;
    }

    end[2] = '\0';

    if (strncmp(response, "HTTP/1.1 101", 12) != 0) {
        char *line_end = strstr(response, "\r\n");

        if (line_end != NULL) {
            *line_end = '\0';
        }

        snprintf(error, error_size, "%s%s: %s", host, path, response);
        return -1;
    }

    char accept[64];
    char expected[64];
    char digest_input[64 + sizeof(WEBSOCKET_GUID)];
    unsigned char digest[20];
    size_t expected_length = 0;

    snprintf(digest_input, sizeof(digest_input), "%s%s", key, WEBSOCKET_GUID);

    if (mbedtls_sha1((unsigned char *)digest_input, strlen(digest_input),
                     digest) != 0 ||
        mbedtls_base64_encode((unsigned char *)expected, sizeof(expected) - 1,
                              &expected_length, digest, sizeof(digest)) != 0) {
        snprintf(error, error_size, "no SHA-1");
        return -1;
    }

    expected[expected_length] = '\0';

    if (header_value(response, "Sec-WebSocket-Accept", accept,
                     sizeof(accept)) < 0 ||
        strcmp(accept, expected) != 0) {
        snprintf(error, error_size, "%s: the upgrade was not accepted", host);
        return -1;
    }

    return take_frames(ws);
}

struct websocket *websocket_open(int fd, const char *host, int port,
                                 const char *path, int tls, char *error,
                                 size_t error_size) {
    if (random_init() < 0) {
        snprintf(error, error_size, "no random number generator");
        return NULL;
    }

    struct websocket *ws = calloc(1, sizeof(struct websocket));

    if (ws == NULL) {
        snprintf(error, error_size, "out of memory");
        return NULL;
    }

    ws->fd = fd;

    if ((tls && tls_start(ws, host, error, error_size) < 0) ||
        upgrade(ws, host, port, path, error, error_size) < 0) {
        websocket_free(ws);
        return NULL;
    }

    return ws;
}

void websocket_free(struct websocket *ws) {
    if (ws == NULL) {
        return;
    }

    if (ws->tls) {
        (void)mbedtls_ssl_close_notify(&ws->ssl);
        mbedtls_ssl_free(&ws->ssl);
        mbedtls_ssl_config_free(&ws->conf);
    }

    free(ws->in);
    free(ws->data);
    free(ws);
}
