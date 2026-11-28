{
  description = "Undergrowth core module: the game engine as a Basecamp core module";

  inputs.logos-module-builder.url = "github:logos-co/logos-module-builder";
  # loam_core 0.7.5 (the shared Delivery transport); only its contract is used here.
  inputs.loam_core.url = "github:vpavlin/loam-basecamp/efaeaec?dir=core";
  inputs.loam_core.inputs.logos-module-builder.follows = "logos-module-builder";
  # storage_module 3.0.2 (Basecamp 0.3 bundles and owns the node); only its contract is used here.
  inputs.storage_module.url = "github:logos-co/logos-storage-module/7548f41ae189917d58c37f0fb6d3a2700b99f59b";
  inputs.storage_module.inputs.logos-module-builder.follows = "logos-module-builder";
  # delivery_module 0.3.3 (the node loam_core runs); only its contract is used, for store catch-up.
  inputs.delivery_module.url = "github:logos-co/logos-delivery-module/1d995bda3128e13f21ed17e0f925f4c04d2bd117";
  inputs.delivery_module.inputs.logos-module-builder.follows = "logos-module-builder";
  # drand_core 0.2.1 (drand quicknet over Delivery, BLS-verified; tlock seal/open) — ADR-0034.
  inputs.drand_core.url = "github:vpavlin/drand-relay/v0.2.1?dir=core";
  inputs.drand_core.inputs.logos-module-builder.follows = "logos-module-builder";

  outputs = inputs@{ logos-module-builder, ... }:
    logos-module-builder.lib.mkLogosModule {
      src = ./.;
      configFile = ./metadata.json;
      flakeInputs = inputs;
    };
}
