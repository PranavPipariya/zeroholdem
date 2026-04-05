.PHONY: test demo web

test:
	cargo test -p zeroholdem-crypto -p zeroholdem-relay

demo:
	./scripts/run_demo_stack.sh

web:
	cd apps/web && npm install && npm run dev
