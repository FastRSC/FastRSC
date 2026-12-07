package main

import (
	"os"
	"strings"
)

// How the fastrsc launcher's container image (tools/launcher/docker/plutonium) points Plutonium at the launcher without
// editing the user's files. Unset, they change nothing.
const (
	// addressEnv is the server's address, in place of settings.toml's [server] address.
	addressEnv = "PLUTONIUM_ADDRESS"
	// passFileEnv names a file whose trimmed contents are the password of every account file whose pass is empty or missing.
	passFileEnv = "PLUTONIUM_PASS_FILE"
)

func envAddress() {
	if address := os.Getenv(addressEnv); address != "" {
		if settings.ServerSettings == nil {
			settings.ServerSettings = &serverSettings{}
		}
		settings.ServerSettings.Address = address
	}
}

func envPassword() (string, error) {
	path := os.Getenv(passFileEnv)
	if path == "" {
		return "", nil
	}
	b, err := os.ReadFile(path)
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(string(b)), nil
}
