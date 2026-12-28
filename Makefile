.PHONY: test lint check docs release-check

test:
	cargo test --locked --all-features

lint:
	cargo fmt --all -- --check
	cargo clippy --locked --all-features --all-targets -- -D warnings

release-check:
	python3 -m unittest discover -s tools -p 'test_*.py'
	cargo package --locked --list

check: lint test release-check
	cargo deny check

docs:
	npm --prefix docs-site ci
	npm --prefix docs-site run build
