{
  description = "Undergrowth core module: the game engine as a Basecamp core module";

  inputs.logos-module-builder.url = "github:logos-co/logos-module-builder";
  # loam_core 0.7.5 (the shared Delivery transport); only its contract is used here.
  inputs.loam_core.url = "github:vpavlin/loam-basecamp/efaeaec?dir=core";
  inputs.loam_core.inputs.logos-module-builder.follows = "logos-module-builder";

  outputs = inputs@{ logos-module-builder, ... }:
    logos-module-builder.lib.mkLogosModule {
      src = ./.;
      configFile = ./metadata.json;
      flakeInputs = inputs;
    };
}
