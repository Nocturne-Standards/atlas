# =============================================================================
# Atlas contract Makefile (crates/atlas)
# =============================================================================
# WASM + data-driver targets for the Atlas registry contract.
#
# Prerequisites:
#   - Rust 1.96.1 with wasm32-unknown-unknown (see rust-toolchain.toml)
#   - jq (for parsing cargo metadata)
#   - wasm-opt (optional, for smaller binaries: https://github.com/WebAssembly/binaryen)
#
# Usage:
#   make wasm       - Build optimized contract WASM
#   make wasm-dd    - Build optimized data-driver WASM
#   make all-wasm   - Build both contract and data-driver WASMs
#   make test       - Run all tests
#   make clippy     - Run clippy lints
#   make clean      - Clean build artifacts
#   make help       - Show all available targets
# =============================================================================

# -----------------------------------------------------------------------------
# Configuration (override these as needed)
# -----------------------------------------------------------------------------

# Contract feature name
CONTRACT_FEATURE ?= contract

# Data-driver feature name
DD_FEATURE ?= data-driver-js

# WASM optimization level: -O0, -O1, -O2, -O3, -O4, -Os, -Oz
WASM_OPT_LEVEL ?= -Oz

# Release builds (root `make release-wasm`) set REQUIRE_WASM_OPT=1 and need
# exactly this binaryen version.
REQUIRE_WASM_OPT ?= 0
WASM_OPT_VERSION ?= 116

# Stack size for contract WASM (64KB default)
STACK_SIZE ?= 65536

# -----------------------------------------------------------------------------
# Auto-detected variables (do not modify)
# -----------------------------------------------------------------------------

# The WASM file is named after the [lib] target, not the package: the package
# is nocturne-atlas*, the lib (and so the .wasm) keeps the short name.
CRATE_LIB_NAME := $(shell cargo metadata --no-deps --format-version 1 \
	--manifest-path Cargo.toml | jq -r '.packages[] | \
	select(.manifest_path == "$(realpath Cargo.toml)") | .targets[] | \
	select(.kind | index("cdylib")) | .name')
CRATE_NAME := $(subst -,_,$(CRATE_LIB_NAME))

WORKSPACE_ROOT := $(shell cargo metadata --no-deps --format-version 1 \
	--manifest-path Cargo.toml | jq -r '.workspace_root')

# Source paths end up in the contract (panic locations of dependencies and of
# std code such as BTreeMap), and their length shifts every later data address.
# Remap each root that differs between machines: Cargo's home (not always under
# $HOME), the toolchain sysroot (names the host triple), and the workspace.
CARGO_HOME_DIR := $(if $(CARGO_HOME),$(CARGO_HOME),$(HOME)/.cargo)
RUST_SYSROOT := $(shell rustc --print sysroot)

WASM_OPT ?= $(shell command -v wasm-opt 2>/dev/null)
WASM_TARGET := wasm32-unknown-unknown

# Contract WASM paths (separate target dir to avoid conflicts)
CONTRACT_TARGET_DIR := $(WORKSPACE_ROOT)/target/contract
CONTRACT_WASM_DIR := $(CONTRACT_TARGET_DIR)/$(WASM_TARGET)/release
CONTRACT_WASM_FILE := $(CONTRACT_WASM_DIR)/$(CRATE_NAME).wasm

# Data-driver WASM paths (separate target dir to avoid conflicts)
DD_TARGET_DIR := $(WORKSPACE_ROOT)/target/data-driver
DD_WASM_DIR := $(DD_TARGET_DIR)/$(WASM_TARGET)/release
DD_WASM_FILE := $(DD_WASM_DIR)/$(CRATE_NAME).wasm

# -----------------------------------------------------------------------------
# Reusable macros
# -----------------------------------------------------------------------------

# Usage: $(call optimize-wasm,path/to/file.wasm)
# Cargo hard-links the release output to release/deps/. wasm-opt writes to a new
# file that is moved over the release path: that replaces the link and never
# rewrites the cargo output, so a second run starts from the same input.
# With REQUIRE_WASM_OPT=1 (the root `make release-wasm`), a missing wasm-opt or
# one that is not version $(WASM_OPT_VERSION) is an error: the deployed hash
# depends on it.
define optimize-wasm
	@if [ -n "$(WASM_OPT)" ]; then \
		if [ "$(REQUIRE_WASM_OPT)" = "1" ] && ! "$(WASM_OPT)" --version | grep -q "version $(WASM_OPT_VERSION) ("; then \
			echo "Error: release builds need wasm-opt version $(WASM_OPT_VERSION), found: $$("$(WASM_OPT)" --version)"; \
			exit 1; \
		fi; \
		echo "Optimizing with wasm-opt $(WASM_OPT_LEVEL)..."; \
		"$(WASM_OPT)" $(WASM_OPT_LEVEL) --strip-debug $(1) -o $(basename $(1)).opt.wasm && \
		mv $(basename $(1)).opt.wasm $(1); \
	elif [ "$(REQUIRE_WASM_OPT)" = "1" ]; then \
		echo "Error: release builds need wasm-opt version $(WASM_OPT_VERSION) (binaryen). Not found."; \
		exit 1; \
	else \
		echo "Note: wasm-opt not found, skipping optimization. Do not deploy this build."; \
		echo "Install binaryen: https://github.com/WebAssembly/binaryen"; \
	fi
endef

# Usage: $(call require-tool,tool-name,install-command)
define require-tool
	@if ! command -v $(1) >/dev/null 2>&1; then \
		echo "Error: $(1) not found."; \
		echo "Install with: $(2)"; \
		exit 1; \
	fi
endef

# -----------------------------------------------------------------------------
# Default target
# -----------------------------------------------------------------------------

all: wasm

# -----------------------------------------------------------------------------
# Build targets
# -----------------------------------------------------------------------------

# --allow-undefined: since rustc 1.93 the wasm32-unknown-unknown target no longer
# passes it, and the host imports (emit, hd, panic, caller, ...) are undefined
# symbols the Dusk VM supplies at instantiation. Without the flag the link fails.
.PHONY: wasm
wasm: ## Build contract WASM (optimizes if wasm-opt available)
	@echo "Building contract WASM: $(CRATE_NAME)"
	@CARGO_TARGET_DIR=$(CONTRACT_TARGET_DIR) \
		RUSTFLAGS="$(RUSTFLAGS) --remap-path-prefix $(CARGO_HOME_DIR)=/cargo --remap-path-prefix $(RUST_SYSROOT)=/sysroot --remap-path-prefix $(WORKSPACE_ROOT)=/workspace -C link-args=-zstack-size=$(STACK_SIZE) -C link-arg=--allow-undefined" \
		cargo build \
			--release \
			--locked \
			--features $(CONTRACT_FEATURE) \
			--color=always \
			--target $(WASM_TARGET)
	$(call optimize-wasm,$(CONTRACT_WASM_FILE))
	@echo "Contract WASM: $(CONTRACT_WASM_FILE)"

.PHONY: wasm-dd
wasm-dd: ## Build data-driver WASM (optimizes if wasm-opt available)
	@echo "Building data-driver WASM: $(CRATE_NAME) (feature: $(DD_FEATURE))"
# Data-driver doesn't use build-std because it runs off-chain (browser/Node)
# and may need std features. No stack size constraint needed.
	@CARGO_TARGET_DIR=$(DD_TARGET_DIR) \
		RUSTFLAGS="$(RUSTFLAGS) --remap-path-prefix $(HOME)=" \
		cargo build --locked \
			--release \
			--features $(DD_FEATURE) \
			--color=always \
			--target $(WASM_TARGET)
	$(call optimize-wasm,$(DD_WASM_FILE))
	@echo "Data-driver WASM: $(DD_WASM_FILE)"

.PHONY: all-wasm
all-wasm: wasm wasm-dd ## Build both contract and data-driver WASMs

# -----------------------------------------------------------------------------
# File targets (for dependency tracking)
# -----------------------------------------------------------------------------

$(CONTRACT_WASM_FILE): wasm
$(DD_WASM_FILE): wasm-dd

# -----------------------------------------------------------------------------
# Test target
# -----------------------------------------------------------------------------

.PHONY: test
test: $(CONTRACT_WASM_FILE) ## Build contract WASM and run tests
	@cargo test --locked --release

# -----------------------------------------------------------------------------
# Development tools
# -----------------------------------------------------------------------------

.PHONY: clippy
clippy: ## Run clippy with strict warnings
	@cargo clippy --locked \
		--release \
		--features $(CONTRACT_FEATURE) \
		--target $(WASM_TARGET) \
		-- -D warnings

.PHONY: doc
doc: ## Build documentation
	@cargo doc --release

# -----------------------------------------------------------------------------
# Utility targets
# -----------------------------------------------------------------------------

.PHONY: echo
echo: ## Print contract WASM path
	@echo $(CONTRACT_WASM_FILE)

.PHONY: echo-dd
echo-dd: ## Print data-driver WASM path
	@echo $(DD_WASM_FILE)

.PHONY: clean
clean: ## Clean all build artifacts
	@cargo clean
	@rm -rf $(CONTRACT_TARGET_DIR) $(DD_TARGET_DIR)

.PHONY: help
help: ## Show this help message
	@echo "Atlas contract Makefile - $(CRATE_NAME)"
	@echo ""
	@echo "Usage: make [target]"
	@echo ""
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-15s\033[0m %s\n", $$1, $$2}'
	@echo ""
	@echo "Configuration (override with make VAR=value):"
	@echo "  CONTRACT_FEATURE  Contract feature name (current: $(CONTRACT_FEATURE))"
	@echo "  DD_FEATURE        Data-driver feature name (current: $(DD_FEATURE))"
	@echo "  WASM_OPT_LEVEL    Optimization level (current: $(WASM_OPT_LEVEL))"
	@echo "  STACK_SIZE        Contract stack size (current: $(STACK_SIZE))"
