install-hooks:
    git config core.hooksPath .githooks

check:
    cd blood && blood check

test *TARGETS:
    cd blood && blood test {{TARGETS}}

run *FLAGS:
    cd blood && blood run app.main -- {{FLAGS}}

# Desktop (macOS)
bundle:
    blood/packaging/package.sh --release

bundle-debug:
    blood/packaging/package.sh --debug

dmg:
    blood/packaging/dmg.sh

release VERSION:
    blood/packaging/release.sh {{VERSION}}

deploy-site:
    blood/packaging/deploy-site.sh

install:
    blood/packaging/install.sh

test-packaging:
    python3 -m unittest discover -s blood/packaging/tests

qa:
    blood/check.sh
