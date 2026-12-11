# shellcheck shell=bash
# Sourced by lib-host.sh and real-run.sh: one place for the Delivery pins.
# Delivery 0.4.1 requires rln_module, which requires rln_lez_module and membership_allocation_client_module.
# The revs are the ones in Delivery v0.4.1's flake.lock (tag rln-0.4.0 in each repo). See docs/pins.md.
DELIVERY_FLAKES=(
  github:logos-co/logos-delivery-module/v0.4.1                                                 # delivery_module 0.4.1
  github:logos-co/logos-rln-module/3ecb3ee35697700d90d9b1d004cfd5c2e2064358                    # rln_module 0.20.0
  github:logos-co/logos-rln-lez-module/215be96b8b115741c332d53fa03f6d6f31207044                # rln_lez_module 6.3.0
  github:logos-co/logos-membership-allocation-client-module/e9cef12455b577088a485142e41e65a564047f15 # membership_allocation_client_module 0.3.3
)
