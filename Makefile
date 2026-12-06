# Atlas workspace Makefile — wasm, knot-wasm, test, clippy, fmt.
# Not a generic contract template.

WASM_TARGET := wasm32-unknown-unknown

# sha256sum on Linux, shasum on macOS: either may be missing on the other.
SHA256 := $(shell command -v sha256sum >/dev/null 2>&1 && echo sha256sum || echo "shasum -a 256")
# Expected sha256 of the release atlas.wasm built on Linux by CI.
RELEASE_PIN := crates/atlas/release/atlas.wasm.sha256

# -----------------------------------------------------------------------------
# Knot (public git) — WASM for atlas e2e against registry/proposals
# -----------------------------------------------------------------------------

KNOT_REPO ?= https://github.com/Nocturne-Standards/knot.git
# Knot commit whose registry, proposals and data contracts the e2e suite builds.
# It is the commit nocturne-knot-encoding 0.1.x was published from; keep the two
# in step. Override with KNOT_REV=.
KNOT_REV ?= 3ebcbf0db9b161180592c74159bfa5b71b705931
KNOT_SRC := $(CURDIR)/target/knot-src
KNOT_REGISTRY_WASM := $(KNOT_SRC)/target/contract/$(WASM_TARGET)/release/knot_registry.wasm
KNOT_PROPOSALS_WASM := $(KNOT_SRC)/target/contract/$(WASM_TARGET)/release/knot_proposals.wasm
# The data contracts bake in the Atlas id they call. The e2e suite deploys Atlas
# under 0xa7 x 32 (ATLAS_ID in crates/atlas/tests/e2e_multisig.rs).
KNOT_E2E_ATLAS_PIN := a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7
KNOT_REGISTRY_DATA_WASM := $(KNOT_SRC)/target/contract/$(WASM_TARGET)/release/knot_registry_data.wasm
KNOT_PROPOSALS_DATA_WASM := $(KNOT_SRC)/target/contract/$(WASM_TARGET)/release/knot_proposals_data.wasm

.PHONY: knot-wasm
knot-wasm: ## Clone knot @ KNOT_REV and build registry, proposals and their data contracts as WASM
	@if [ -z "$(KNOT_REV)" ]; then \
		echo "Error: KNOT_REV empty"; \
		exit 1; \
	fi
	@if [ ! -d "$(KNOT_SRC)/.git" ]; then \
		echo "Cloning knot → $(KNOT_SRC)"; \
		git clone "$(KNOT_REPO)" "$(KNOT_SRC)"; \
	fi
	@echo "Checking out knot $(KNOT_REV)"
	@git -C "$(KNOT_SRC)" fetch origin
	@git -C "$(KNOT_SRC)" checkout -f "$(KNOT_REV)"
	@$(MAKE) -C "$(KNOT_SRC)/crates/knot-registry" wasm
	@$(MAKE) -C "$(KNOT_SRC)/crates/knot-proposals" wasm
	@$(MAKE) -C "$(KNOT_SRC)/crates/knot-registry-data" wasm ATLAS_PIN_HEX=$(KNOT_E2E_ATLAS_PIN)
	@$(MAKE) -C "$(KNOT_SRC)/crates/knot-proposals-data" wasm ATLAS_PIN_HEX=$(KNOT_E2E_ATLAS_PIN)

.PHONY: example-wasm
example-wasm: ## Build the counter and front-door example WASM
	@$(MAKE) -C crates/atlas-example-counter wasm
	@$(MAKE) -C crates/atlas-example-front wasm ATLAS_PIN_HEX=$(KNOT_E2E_ATLAS_PIN)

.PHONY: wasm
wasm: ## Build atlas + atlas-test-proxy + example consumer contract WASM
	@$(MAKE) -C crates/atlas wasm
	@$(MAKE) -C crates/atlas-test-proxy wasm
	@$(MAKE) example-wasm

# Deployed bytecode: clean build, wasm-opt required at the pinned version. The
# hash printed here is the hash a deploy of this release submits.
.PHONY: release-wasm
release-wasm: ## Build atlas.wasm for deploy (wasm-opt required, clean build) and print its sha256
	@test "$$(rustc --version | cut -d' ' -f2)" = "1.94.0" || { \
		echo "release-wasm: rustc must be 1.94.0 (found: $$(rustc --version)). Use rustup so rust-toolchain.toml applies."; exit 1; }
	@if [ -f "$${CARGO_HOME:-$$HOME/.cargo}/config.toml" ] || [ -f "$${CARGO_HOME:-$$HOME/.cargo}/config" ]; then \
		echo "release-wasm: note: a Cargo config exists in CARGO_HOME; [profile], [patch] or [source] there would change the bytes."; fi
	@rm -rf target/contract
	@env -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS -u CARGO_BUILD_RUSTFLAGS \
		$$(env | sed -n 's/^\(CARGO_PROFILE_[^=]*\)=.*/-u \1/p') \
		$(MAKE) -C crates/atlas wasm REQUIRE_WASM_OPT=1
	@f=target/contract/$(WASM_TARGET)/release/atlas.wasm; \
		echo "wasm-opt: $$(wasm-opt --version)"; \
		echo "size:     $$(wc -c < $$f | tr -d ' ') bytes"; \
		got="$$($(SHA256) $$f | cut -d' ' -f1)"; \
		want="$$(cut -d' ' -f1 $(RELEASE_PIN))"; \
		echo "sha256:   $$got"; \
		if [ "$$got" = "$$want" ]; then echo "pin:      matches $(RELEASE_PIN)"; \
		else echo "pin:      DIFFERS from $(RELEASE_PIN) ($$want)"; fi

# CI gate: the release build must equal the committed pin. A contract change
# updates crates/atlas/release/atlas.wasm.sha256 in the same pull request, with
# the hash CI prints (a macOS build differs: docs/versioning.md).
.PHONY: release-wasm-check
release-wasm-check: release-wasm ## release-wasm, then fail unless the hash equals the committed pin
	@got="$$($(SHA256) target/contract/$(WASM_TARGET)/release/atlas.wasm | cut -d' ' -f1)"; \
		want="$$(cut -d' ' -f1 $(RELEASE_PIN))"; \
		if [ "$$got" != "$$want" ]; then \
			echo "release-wasm-check: atlas.wasm is $$got, $(RELEASE_PIN) pins $$want."; \
			echo "release-wasm-check: if the contract changed on purpose, write the new hash to $(RELEASE_PIN)."; \
			exit 1; \
		fi; \
		echo "release-wasm-check: matches $(RELEASE_PIN)"

# Guards the wasm-opt step: it must not feed its own output back in.
.PHONY: check-wasm-idempotent
check-wasm-idempotent: ## Run `make wasm` twice and fail if atlas.wasm's sha256 differs
	@f=target/contract/$(WASM_TARGET)/release/atlas.wasm; \
		$(MAKE) wasm >/dev/null && first=$$(shasum -a 256 $$f | cut -d' ' -f1) && \
		$(MAKE) wasm >/dev/null && second=$$(shasum -a 256 $$f | cut -d' ' -f1) && \
		echo "first:  $$first" && echo "second: $$second" && \
		test "$$first" = "$$second" || { echo "check-wasm-idempotent: sha256 changed between builds"; exit 1; }

.PHONY: test
test: wasm knot-wasm ## Build WASM then cargo test --locked --workspace --release
	@test -f "$(KNOT_REGISTRY_WASM)" && test -f "$(KNOT_PROPOSALS_WASM)" && test -f "$(KNOT_REGISTRY_DATA_WASM)" && test -f "$(KNOT_PROPOSALS_DATA_WASM)"
	@ATLAS_PIN_HEX=$(KNOT_E2E_ATLAS_PIN) cargo test --locked --workspace --release

.PHONY: clippy
clippy: wasm knot-wasm ## Workspace clippy then wasm-target clippy for contracts
	@test -f "$(KNOT_REGISTRY_WASM)" && test -f "$(KNOT_PROPOSALS_WASM)" && test -f "$(KNOT_REGISTRY_DATA_WASM)" && test -f "$(KNOT_PROPOSALS_DATA_WASM)"
	@ATLAS_PIN_HEX=$(KNOT_E2E_ATLAS_PIN) cargo clippy --locked --workspace --all-targets --release -- -D warnings
	@$(MAKE) -C crates/atlas clippy
	@$(MAKE) -C crates/atlas-test-proxy clippy

.PHONY: fmt
fmt: ## rustfmt check
	@cargo fmt --all --check

.PHONY: evm-fmt
evm-fmt: ## forge fmt check for evm/. Not part of `make test`.
	@export PATH="$$HOME/.foundry/bin:$$PATH"; forge fmt --check --root evm

.PHONY: evm-test
evm-test: ## forge test for evm/. Not part of `make test`.
	@export PATH="$$HOME/.foundry/bin:$$PATH"; forge test --root evm

.PHONY: deny
deny: ## cargo deny: licences, sources and advisories (deny.toml)
	@cargo deny check

.PHONY: evm-script-test
evm-script-test: ## Stubbed runs of evm/script/deploy.sh (resume, verification) and drift.sh. Not part of `make test`.
	@bash evm/script/deploy_resume_test.sh
	@bash evm/script/drift_test.sh

.PHONY: clean
clean: ## Clean cargo + contract/data-driver target dirs
	@cargo clean
	@rm -rf target/contract target/data-driver

.PHONY: help
help: ## Show this help message
	@echo "Atlas workspace Makefile — registry contract, host types, test proxy"
	@echo ""
	@echo "Usage: make [target]"
	@echo ""
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-15s\033[0m %s\n", $$1, $$2}'
