package main

import (
	"os"
	"path/filepath"
	"testing"
)

func write(t *testing.T, dir, name, text string) string {
	t.Helper()
	path := filepath.Join(dir, name)
	if err := os.WriteFile(path, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

func TestAddressFromEnv(t *testing.T) {
	path := write(t, t.TempDir(), "settings.toml", "[server]\naddress = \"game.example:43235\"\n")
	settings = config{}
	parseConfig(path)
	if got := settings.ServerSettings.Address; got != "game.example:43235" {
		t.Errorf("unset: address %q, want settings.toml's", got)
	}

	t.Setenv(addressEnv, "launcher:43594")
	settings = config{}
	parseConfig(path)
	if got := settings.ServerSettings.Address; got != "launcher:43594" {
		t.Errorf("address %q, want %s's", got, addressEnv)
	}

	settings = config{}
	parseConfig(write(t, t.TempDir(), "settings.toml", "[accounts]\ndirectory = \"accounts\"\n"))
	if got := settings.ServerSettings.Address; got != "launcher:43594" {
		t.Errorf("no [server]: address %q, want %s's", got, addressEnv)
	}
}

func TestPasswordFromEnvFile(t *testing.T) {
	dir := t.TempDir()
	empty := write(t, dir, "Wren.toml", "[account]\nuser = \"Wren\"\npass = \"\"\n")
	own := write(t, dir, "Alder.toml", "[account]\nuser = \"Alder\"\npass = \"mine\"\n")
	password := func(path string) string {
		t.Helper()
		acct, err := loadAccount(path)
		if err != nil {
			t.Fatal(err)
		}
		return acct.password
	}

	if got := password(empty); got != "" {
		t.Errorf("unset: pass %q, want the file's empty one", got)
	}

	t.Setenv(passFileEnv, write(t, dir, ".token", " abcdefghij0123456789\n"))
	if got := password(empty); got != "abcdefghij0123456789" {
		t.Errorf("empty pass: %q, want %s's trimmed contents", got, passFileEnv)
	}
	if got := password(write(t, dir, "Oak.toml", "[account]\nuser = \"Oak\"\n")); got != "abcdefghij0123456789" {
		t.Errorf("no pass: %q, want %s's trimmed contents", got, passFileEnv)
	}
	if got := password(own); got != "mine" {
		t.Errorf("own pass: %q, want it kept", got)
	}

	t.Setenv(passFileEnv, filepath.Join(dir, "missing"))
	if _, err := loadAccount(empty); err == nil {
		t.Errorf("a missing %s loaded the account", passFileEnv)
	}
}
