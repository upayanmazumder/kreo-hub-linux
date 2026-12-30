SHELL := /bin/bash
.DEFAULT_GOAL := help

PREFIX ?= /usr
DESTDIR ?=

HELPER_CC ?= x86_64-w64-mingw32-gcc
HELPER := target/helper/kreo-hub-helper.exe

DBUS_SESSION := dbus-run-session --config-file=tests/dbus-session.conf --

.PHONY: help
help: ## List the targets
	@grep -hE '^[a-zA-Z0-9_-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "} {printf "  %-16s %s\n", $$1, $$2}'

.PHONY: check
check: ## Run the CI commands: format check, clippy and tests
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
	$(DBUS_SESSION) cargo test --workspace --all-features --locked

.PHONY: fmt
fmt: ## Format the code
	cargo fmt --all

.PHONY: test
test: ## Run the tests on a private session bus
	$(DBUS_SESSION) cargo test --workspace --all-features --locked

.PHONY: deny
deny: ## Check licenses and advisories with cargo-deny
	cargo deny check

.PHONY: helper
helper: $(HELPER) ## Build the Win32 helper with mingw-w64

$(HELPER): helper/kreo-hub-helper.c
	@mkdir -p target/helper
	$(HELPER_CC) -std=c11 -O2 -Wall -Wextra -Werror -mconsole \
		-o $(HELPER) helper/kreo-hub-helper.c

.PHONY: build-release
build-release: ## Build the release binaries
	cargo build --release --locked --workspace

ASSETS := target/dist-assets
INSTALL_DIR := install -d -m 0755
INSTALL_FILE := install -m 0644
INSTALL_BIN := install -m 0755
BINS := kreo-hub kreo-hubd kreo-hub-settings
ROOT = $(DESTDIR)$(PREFIX)

.PHONY: dist-assets
dist-assets: ## Generate the man pages and shell completions
	cargo xtask dist-assets --out $(ASSETS)

.PHONY: install
install: build-release dist-assets $(HELPER) ## Install to DESTDIR and PREFIX
	$(MAKE) install-files

.PHONY: install-files
install-files: ## Install the built files without building them
	@test -d $(ASSETS) || { echo "Run make dist-assets first." >&2; exit 1; }
	$(INSTALL_DIR) $(ROOT)/bin $(ROOT)/lib/kreo-hub-linux $(ROOT)/lib/systemd/user \
		$(ROOT)/lib/udev/rules.d $(ROOT)/share/pipewire/pipewire-pulse.conf.d \
		$(ROOT)/share/applications $(ROOT)/share/icons/hicolor/scalable/apps \
		$(ROOT)/share/metainfo $(ROOT)/share/man/man1 $(ROOT)/share/man/man8 \
		$(ROOT)/share/bash-completion/completions $(ROOT)/share/zsh/site-functions \
		$(ROOT)/share/fish/vendor_completions.d $(ROOT)/share/licenses/kreo-hub-linux
	for bin in $(BINS); do $(INSTALL_BIN) target/release/$$bin $(ROOT)/bin/$$bin; done
	$(INSTALL_FILE) $(HELPER) $(ROOT)/lib/kreo-hub-linux/kreo-hub-helper.exe
	sed 's#^ExecStart=/usr/bin/#ExecStart=$(PREFIX)/bin/#' dist/kreo-hub.service > $(ROOT)/lib/systemd/user/kreo-hub.service
	chmod 0644 $(ROOT)/lib/systemd/user/kreo-hub.service
	$(INSTALL_FILE) dist/70-kreo-hub-linux.rules $(ROOT)/lib/udev/rules.d/70-kreo-hub-linux.rules
	$(INSTALL_FILE) dist/60-kreo-hub-linux.conf $(ROOT)/share/pipewire/pipewire-pulse.conf.d/60-kreo-hub-linux.conf
	$(INSTALL_FILE) dist/dev.upayan.KreoHub.desktop $(ROOT)/share/applications/dev.upayan.KreoHub.desktop
	$(INSTALL_FILE) dist/dev.upayan.KreoHub.svg $(ROOT)/share/icons/hicolor/scalable/apps/dev.upayan.KreoHub.svg
	$(INSTALL_FILE) dist/dev.upayan.KreoHub.metainfo.xml $(ROOT)/share/metainfo/dev.upayan.KreoHub.metainfo.xml
	if [ -d contrib ]; then \
		find contrib -type f -print0 | while IFS= read -r -d '' file; do \
			$(INSTALL_FILE) -D "$$file" "$(ROOT)/share/kreo-hub-linux/$$file"; \
		done; \
	fi
	$(INSTALL_FILE) $(ASSETS)/man/kreo-hub.1 $(ASSETS)/man/kreo-hub-settings.1 $(ROOT)/share/man/man1/
	$(INSTALL_FILE) $(ASSETS)/man/kreo-hubd.8 $(ROOT)/share/man/man8/kreo-hubd.8
	$(INSTALL_FILE) $(ASSETS)/completions/kreo-hub.bash $(ROOT)/share/bash-completion/completions/kreo-hub
	$(INSTALL_FILE) $(ASSETS)/completions/_kreo-hub $(ROOT)/share/zsh/site-functions/_kreo-hub
	$(INSTALL_FILE) $(ASSETS)/completions/kreo-hub.fish $(ROOT)/share/fish/vendor_completions.d/kreo-hub.fish
	$(INSTALL_FILE) LICENSE $(ROOT)/share/licenses/kreo-hub-linux/LICENSE

.PHONY: install-check
install-check: ## Install into a temp directory and compare it with docs/spec/install-layout.md
	stage="$$(mktemp -d)" && $(MAKE) install DESTDIR="$$stage" PREFIX=$(PREFIX) && tests/install-check.sh "$$stage$(PREFIX)"
