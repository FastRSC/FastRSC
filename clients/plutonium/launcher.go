package main

// Started by the fastrsc launcher (-launcher), Plutonium reads its login from standard input, a key=value line each:
// address= the world (a ws:// or wss:// URL, or tcp://host:port), one account= line per character to play, and token=
// the launcher's session token, which every account logs in with in the password's place. The world's RSA key is read
// from the world itself. An account file in the accounts directory whose user is one of those characters gives it its
// script and settings; its password is not used. The token is kept in memory only. Run by hand, Plutonium reads the
// same lines from the launcher's login file in the folder it runs in.

import (
	"bufio"
	"context"
	"errors"
	"fmt"
	"io"
	"math/big"
	"net"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/coder/websocket"
)

// launcherLoginFile is the login the launcher writes into the folder it makes for Plutonium (~/FastRSC/Plutonium), in
// standard input's lines, for a run by hand there; the token in it is the launcher's session's, as on standard input.
const launcherLoginFile = "fastrsc-login.txt"

type launcherLogin struct {
	address  string
	accounts []string
	token    string
}

func readLauncherLogin(in io.Reader) (*launcherLogin, error) {
	l := &launcherLogin{}
	s := bufio.NewScanner(in)
	for s.Scan() {
		key, value, ok := strings.Cut(s.Text(), "=")
		if !ok {
			continue
		}
		value = strings.TrimSpace(value)
		switch strings.TrimSpace(key) {
		case "address":
			l.address = value
		case "account":
			if value != "" {
				l.accounts = append(l.accounts, value)
			}
		case "token":
			l.token = value
		}
	}
	if err := s.Err(); err != nil {
		return nil, err
	}
	if l.address == "" || len(l.accounts) == 0 || l.token == "" {
		return nil, errors.New("the launcher's login lacks its address, an account or the token")
	}
	return l, nil
}

// tokenFile is the launcher's token's file, which the folder's login file names (token-file); "" when none.
var tokenFile string

// launcherToken is the launcher's token, read from its file at each call; false when there is none.
func launcherToken() (string, bool) {
	if tokenFile == "" {
		return "", false
	}
	b, err := os.ReadFile(tokenFile)
	if err != nil {
		fmt.Printf("[BOT] The launcher's token could not be read: %s\n", err)
		return "", false
	}
	t := strings.TrimSpace(string(b))
	return t, t != ""
}

// readLauncherWorld reads the login file of the folder Plutonium is run from: its address and the token's file, the
// accounts being the folder's own account files, each logging in with the token.
func readLauncherWorld(path string) (*launcherLogin, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	l := &launcherLogin{}
	s := bufio.NewScanner(f)
	for s.Scan() {
		key, value, ok := strings.Cut(s.Text(), "=")
		switch {
		case ok && strings.TrimSpace(key) == "address":
			l.address = strings.TrimSpace(value)
		case ok && strings.TrimSpace(key) == "token-file":
			tokenFile = strings.TrimSpace(value)
		}
	}
	if err := s.Err(); err != nil {
		return nil, err
	}
	if l.address == "" {
		return nil, errors.New("it names no address")
	}
	return l, nil
}

// isLoopback is whether host is a loopback address written out; no name is looked up.
func isLoopback(host string) bool {
	ip := net.ParseIP(host)
	return ip != nil && ip.IsLoopback()
}

// serverAddress is what settings.ServerSettings.Address holds for a launcher's address: a WebSocket URL as it is, a
// tcp:// address as host:port.
func serverAddress(address string) (string, error) {
	u, err := url.Parse(address)
	if err != nil {
		return "", err
	}
	scheme := strings.ToLower(u.Scheme)
	if scheme != "ws" && scheme != "wss" && scheme != "tcp" {
		return "", fmt.Errorf("not a ws://, wss:// or tcp:// address: %s", address)
	}
	if u.Host == "" || u.User != nil || u.RawQuery != "" || u.ForceQuery || u.Fragment != "" ||
		scheme == "tcp" && (u.Port() == "" || u.Path != "" && u.Path != "/") {
		return "", fmt.Errorf("not a server address: %s", address)
	}
	// without TLS the token and the world's RSA key cross the network in the clear
	if scheme != "wss" && !isLoopback(u.Hostname()) {
		return "", fmt.Errorf("refused: %s is not wss://; only this machine is reached without TLS", address)
	}
	if scheme == "tcp" {
		return u.Host, nil
	}
	return address, nil
}

func isWebSocketAddress(address string) bool {
	a := strings.ToLower(address)
	return strings.HasPrefix(a, "ws://") || strings.HasPrefix(a, "wss://")
}

// dialServer connects to the server: over a WebSocket for a ws:// or wss:// address, each write one binary message and
// the messages read as one stream, the game's bytes as over TCP; else over TCP.
func dialServer() (net.Conn, error) {
	address := settings.ServerSettings.Address
	if !isWebSocketAddress(address) {
		return net.DialTimeout("tcp4", address, connectTimeout*time.Second)
	}
	ctx, cancel := context.WithTimeout(context.Background(), connectTimeout*time.Second)
	defer cancel()
	ws, _, err := websocket.Dial(ctx, address, &websocket.DialOptions{Subprotocols: []string{"binary"}})
	if err != nil {
		return nil, err
	}
	// The server's frames are at most its HttpObjectAggregator's 65536 bytes.
	ws.SetReadLimit(1 << 20)
	return websocket.NetConn(context.Background(), ws, websocket.MessageBinary), nil
}

// launcherAccounts are the launcher's characters, each with the token for its password, and the script and settings of
// the account file naming it, if one does.
func launcherAccounts(l *launcherLogin) []*account {
	files := map[string]*account{}
	dir := filepath.Join(settings.userPath, settings.AccountSettings.Directory)
	entries, err := os.ReadDir(dir)
	if err != nil && !os.IsNotExist(err) {
		fmt.Printf("[BOT] Error reading the accounts directory: %s\n", err)
	}
	for _, e := range entries {
		if !strings.HasSuffix(e.Name(), ".toml") {
			continue
		}
		acct, err := loadAccount(filepath.Join(dir, e.Name()))
		if err != nil {
			fmt.Printf("[BOT] Skipping account file %s: %s\n", e.Name(), err)
			continue
		}
		files[strings.ToLower(acct.username)] = acct
	}
	var accounts []*account
	for _, name := range l.accounts {
		acct, ok := files[strings.ToLower(name)]
		if !ok {
			acct = &account{
				autologin:       true,
				enabled:         true,
				progressDur:     noProgressDurSet,
				needsFirstNotif: true,
				botMessages:     make(chan *botMessage, botMessagesSize),
				botMessageLock:  &sync.Mutex{},
			}
		}
		acct.username = name
		acct.password = l.token
		acct.enabled = true
		accounts = append(accounts, acct)
	}
	return accounts
}

// fetchRSAKey reads the server's RSA key from its configs, as -d does.
func fetchRSAKey() (*big.Int, *big.Int, error) {
	keys, err := requestRSAKeys()
	if err != nil {
		return nil, nil, err
	}
	exp, ok := new(big.Int).SetString(keys.Exponent, 10)
	if !ok {
		return nil, nil, errors.New("the server's RSA exponent is not a number")
	}
	mod, ok := new(big.Int).SetString(keys.Modulus, 10)
	if !ok {
		return nil, nil, errors.New("the server's RSA modulus is not a number")
	}
	return exp, mod, nil
}
