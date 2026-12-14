{
  description = "Undergrowth Quick: the quick-game view (pure QML, ADR-0048) for the undergrowth_core module";

  inputs = {
    logos-module-builder.url = "github:logos-co/logos-module-builder";
    undergrowth_core.url = "path:../undergrowth_core";
    undergrowth_core.inputs.logos-module-builder.follows = "logos-module-builder";
  };

  outputs = inputs@{ logos-module-builder, ... }:
    logos-module-builder.lib.mkLogosQmlModule {
      src = ./.;
      configFile = ./metadata.json;
      flakeInputs = inputs;
    };
}
