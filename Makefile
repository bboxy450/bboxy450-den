# https://github.com/bboxy450/bboxy450-singularity/blob/main/ATTRIBUTION.md
.PHONY: test smoke
test: smoke
build-eden:
	cargo build --locked --bin e-den
smoke: build-eden
	python3 profile_test.py target/debug/e-den
test:
	python3 smoke.py target/debug/e-den
	python3 eden_test.py target/debug/e-den
	python3 subscription_test.py target/debug/e-den

.PHONY: test-formal test-den-install
test: test-formal test-replay
test-den-install: test
test-formal:
	cargo run --locked --example verify_inbox
	python3 -I verification/check.py

.PHONY: build-eden test-replay
test-replay: build-eden
	python3 replay_test.py target/debug/e-den
