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
helper: ## Build the Win32 helper with mingw-w64
	@mkdir -p target/helper
	$(HELPER_CC) -std=c11 -O2 -Wall -Wextra -Werror -mconsole \
		-o $(HELPER) helper/kreo-hub-helper.c

.PHONY: build-release
build-release: ## Build the release binaries
	cargo build --release --locked --workspace

.PHONY: install
install: ## Install to DESTDIR and PREFIX
	@echo "make install is not ready. Issue #10 adds the install layout." >&2
	@exit 1
