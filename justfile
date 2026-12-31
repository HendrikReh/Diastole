# No default build or external actions.
default:
    @just --list

alias clippy := lint
alias clippy-local := lint-local

check:
    @python3 tools/verify.py check

check-local:
    @python3 tools/verify.py check --local

test:
    @python3 tools/verify.py test

test-local:
    @python3 tools/verify.py test --local

lint:
    @python3 tools/verify.py lint

lint-local:
    @python3 tools/verify.py lint --local

assets:
    @python3 tools/verify.py assets

assets-local:
    @python3 tools/verify.py assets --local

audit:
    @python3 tools/verify.py audit

audit-local:
    @python3 tools/verify.py audit --local

smoke:
    @python3 tools/verify.py smoke

smoke-local:
    @python3 tools/verify.py smoke --local

benchmark:
    @python3 tools/verify.py benchmark

benchmark-local:
    @python3 tools/verify.py benchmark --local

verify:
    @python3 tools/verify.py verify

verify-local:
    @python3 tools/verify.py verify --local

release-check:
    @python3 tools/verify.py release-check

release-check-local:
    @python3 tools/verify.py release-check --local

rehearse:
    @python3 tools/verify.py rehearse

rehearse-local:
    @python3 tools/verify.py rehearse --local
