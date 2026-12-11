{
  description = "Cairn core: a private forum for Logos";

  # Pre-built delivery module from the public Logos cache.
  nixConfig = {
    extra-substituters = [ "https://cache.nix.logos.co/public" ];
    extra-trusted-public-keys = [ "public:l4HrXgL4nw246+LBh2SOJyhz64BoGegOYLheT/iIAPU=" ];
  };

  inputs = {
    logos-module-builder.url = "github:logos-co/logos-module-builder/0.4.0";
    # Input name must equal the dependency name. follows = one builder everywhere (basecamp#150).
    # Only the typed client wrapper is generated from this. Basecamp installs its .lgx on its own.
    delivery_module = {
      url = "github:logos-co/logos-delivery-module/v0.4.1";
      inputs.logos-module-builder.follows = "logos-module-builder";
    };
    # Late-joiner snapshots. Same rule: the typed wrapper is built from this, Basecamp bundles the module (3.1.0).
    storage_module = {
      url = "github:logos-co/logos-storage-module/v3.1.0";
      inputs.logos-module-builder.follows = "logos-module-builder";
    };
  };

  outputs = inputs@{ logos-module-builder, ... }:
    logos-module-builder.lib.mkLogosModule {
      src = ./.;
      configFile = ./metadata.json;
      flakeInputs = inputs;
    };
}
