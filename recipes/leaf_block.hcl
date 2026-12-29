entry "LeafBlock.getRenderLayer" {
  kind     = "function"
  hooked   = true
  notes    = "`BlockRenderLayer LeafBlock::getRenderLayer(Block const&, BlockSource&, BlockPos const&) const`: rcx the block type, rdx the block, r8 the block source, r9 the position, the layer in al. It asks the biome at the position for its snow accumulation (a float of the biome) and the temperature at the position (below 0.15 is snowy), then gives 5 (not snowy) or 9 (snowy) for a leaf whose sides are not seen, else 7 or 10; a type whose byte at +378h is not 1 always gives 5. Layers 9 and 10 are the season layers: the render chunk builder takes the layer from this virtual (slot 123), and LeafBlock's `showsSnow` virtual (slot 99) asks the same one, so the vertex colour follows the layer. The class has no RTTI and three tables hold the function, so there is no table check. Recipe 0 is the head: the three argument moves, the biome call, the load of the accumulation and its test against zero. Recipe 1 is in the middle of the same body: the byte test of the type, the second argument moves and call, and the `shl bpl,2; add bpl,5` that makes 5 or 9 of the snowy flag. Both recipes match once on 1.26.70.3 and once on 1.26.71.1. Kept literals: the immediate 1 of the byte test, the shift 2 and the added 5, which are the layer numbers that the loader reads; a build with other numbers must not derive."

  recipe {
    step "pattern" {
      bytes = "48 89 CB 4C 89 C1 4C 89 CA E8 ?? ?? ?? ?? F3 0F 10 40 ?? 0F 57 C9 0F 2E C1 76 ??"
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes      = "80 BB ?? ?? ?? ?? 01 75 ?? 48 89 F9 48 89 F2 E8 ?? ?? ?? ?? 84 C0 74 ?? 40 C0 E5 02 40 80 C5 05"
      literal_ok = [
        "6: the immediate 1 of the byte test of the type",
        "27: shl bpl,2: the snowy flag becomes the layer number 4 more",
        "31: add bpl,5: the layer number 5",
      ]
    }
    step "function_start_of" {}
  }

  check "function_start" {}
}
