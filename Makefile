# One entry point for everyday commands. `make` lists them.
# CI runs the same targets, so a green `make ci` here means a green pipeline.
#
# Hosts without a Rust or Bun toolchain: CARGO="infra/dev/rust.sh cargo" make test-rust
# The analysis gates need jsonschema and cryptography; with uv installed they are fetched on the fly.

SHELL := bash
.SHELLFLAGS := -euo pipefail -c
.DEFAULT_GOAL := help

CARGO ?= cargo
BUN ?= bun
PYTHON ?= $(shell command -v uv >/dev/null 2>&1 \
	&& echo "uv run -q --no-project --python 3.12 --with jsonschema --with cryptography python" \
	|| echo python3)
A := tools/analysis
G := tools/gen
C := tools/check
BACKEND := --manifest-path backend/Cargo.toml

.PHONY: help install dev-db dev-api dev-web fmt lint test test-rust test-web types build-web \
	check check-security check-modules check-plan check-generated gen ci

help: ## List the targets
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | sed 's/:.*## /\t/' | expand -t 18

install: ## Install web dependencies
	cd frontend && $(BUN) install --frozen-lockfile

dev-db: ## Start the dev PostgreSQL (Podman, port 5434) and write backend/.env
	infra/dev/db-podman.sh && infra/dev/env-write.sh

dev-api: ## Run the API gateway against backend/.env
	cd backend && $(CARGO) run --bin edutren-server

dev-web: ## Run the web app in dev mode
	cd frontend && $(BUN) run dev:web

fmt: ## Format Rust code (web files are formatted per file with Biome)
	$(CARGO) fmt $(BACKEND) --all

lint: ## Rust format check and Clippy, with and without module code
	$(CARGO) fmt $(BACKEND) --all -- --check
	$(CARGO) clippy $(BACKEND) --workspace --all-targets -- -D warnings
	$(CARGO) clippy $(BACKEND) -p edutren-server --no-default-features -- -D warnings

test: test-rust test-web ## All unit tests

test-rust: ## Rust tests (the tenant suite needs DATABASE_URL, see infra/dev/test.sh)
	$(CARGO) test $(BACKEND) --workspace

test-web: ## Web tests
	cd frontend && $(BUN) run test

types: ## Web type check
	cd frontend && $(BUN) run check-types

build-web: ## Production build of the web app
	cd frontend && $(BUN) run build

check: check-security check-modules check-plan check-generated ## Every analysis gate CI runs

check-security: ## Authorization, tenancy, personal data, and language gates
	$(PYTHON) $(A)/inventory.py
	$(PYTHON) $(C)/check_endpoint_guards.py
	$(PYTHON) $(A)/fkscan.py
	$(PYTHON) $(C)/db_lint.py
	$(PYTHON) $(C)/scope_lint.py
	$(PYTHON) $(C)/pii_log_lint.py
	$(PYTHON) $(C)/lang_gate.py

check-modules: ## Module manifests, OpenAPI, events, conformance, specs, icons, catalog
	$(PYTHON) docs/system-analysis/specs/validate_manifests.py
	$(PYTHON) $(G)/gen_module_manifests.py --check
	$(PYTHON) docs/system-analysis/specs/validate_manifests.py backend/crates/modules
	$(PYTHON) $(G)/gen_module_openapi.py --check
	$(PYTHON) $(G)/gen_event_catalog.py --check
	$(PYTHON) $(C)/check_event_contracts.py
	$(PYTHON) $(C)/check_module_conformance.py
	$(PYTHON) tools/modules/edutren_pack.py self-test
	$(PYTHON) $(G)/gen_module_migration.py --self-test
	$(PYTHON) $(G)/gen_module_specs.py --check
	$(PYTHON) $(G)/gen_module_icons.py --check
	$(PYTHON) $(G)/gen_module_catalog.py --check

check-plan: ## Plan consistency and shell script syntax
	$(PYTHON) $(C)/check_plan.py
	for file in infra/install/*.sh infra/scripts/*.sh infra/dev/*.sh tools/release/*.sh; do bash -n "$$file"; done

check-generated: ## Generated files match their sources
	$(PYTHON) $(G)/gen_coolify_compose.py --check
	$(PYTHON) $(G)/gen_role_grants.py --check
	$(PYTHON) $(G)/gen_writable_columns.py
	$(PYTHON) $(G)/gen_ui_capabilities.py
	$(CARGO) fmt $(BACKEND) --all
	git diff --exit-code -- frontend/apps/web/src/lib/app/capabilities.ts \
		backend/crates/edutren-core/src/writable_columns.rs

gen: ## Rewrite every generated file after routes, migrations, or modules change
	$(PYTHON) $(G)/gen_module_manifests.py
	$(PYTHON) $(G)/gen_module_openapi.py
	$(PYTHON) $(G)/gen_event_catalog.py
	$(PYTHON) $(G)/gen_module_specs.py
	$(PYTHON) $(G)/gen_module_icons.py
	$(PYTHON) $(G)/gen_module_catalog.py
	$(PYTHON) $(G)/gen_coolify_compose.py
	$(PYTHON) $(G)/gen_role_grants.py
	$(PYTHON) $(G)/gen_writable_columns.py
	$(PYTHON) $(G)/gen_ui_capabilities.py
	$(CARGO) fmt $(BACKEND) --all

ci: lint test types build-web check ## Everything CI runs, in one go
