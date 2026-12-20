entry "ItemInHandRenderer.mMatBlendBlock" {
  kind     = "field"
  notes    = "Offset of mce::MaterialPtr ItemInHandRenderer::mMatBlendBlock: 1D8h on 26.51 (header 472: ActorShaderManager 38h, two ItemStack, then the materials from 198h), the material that the ghost draws with. The ItemInHandRenderer constructor is the only function that loads the entity_alphablend_nocolor text; it builds each material from its name and stores it in member order: entity_alphablend (FNV hash B6D69B17EEBE1A1Eh) goes to this+1D8h and entity_alphablend_nocolor to +1E8h. For each material it moves the hash, calls the material lookup and stores the material pointer (`mov rdx,[rbp+..]; mov rcx,[rbp+..]; mov [rdx+1D8h],rcx`). The recipe finds the constructor by that text and reads the store displacement. The recipe starts at that store (`mov [rdx+disp],rcx`, offset 0) and runs forward over the two shared_ptr releases and the name string release to the setup of the next material, entity_alphablend_nocolor (`lea r9,[rip+..]; mov edx,19h`); the name length 19h is the one kept byte, and it picks the store before it. It is one pattern_any with one alternative per shape (the frame offsets of the 26.60 constructor take disp32 forms). Range window 1C8h..1E8h. Value 1D8h on 26.51, 1E0h on 26.60. What changed in 6ad79ee4-17d51891a1119914 (26.60): the member moved by 8h, the constructor adds a nop after each direct call, and its temporaries moved to frame offsets above 80h, so the 26.51 pattern (from the hash load over the lookup call to the store) did not match; no common alignment from the hash to the store exists on both builds, so the anchor moved to the bytes after the store. The value is read as an offset by the mod; no mirror. Would have survived with a better recipe. What changed in 6afa4e47-dadc375797a3d31a (preview 26.70.26): the constructor was restructured: the materials are built from a string view held on the stack (the name length is a `mov qword ptr [rbp+..],imm` store, not an edx load) and the class lost 148h bytes of members before the materials, so this member is at 98h (every material that exists on both builds moved by exactly -148h: entity_alphablend 1E0h to 98h, entity_alphablend_nocolor 1F0h to A8h, and the four other materials the constructor builds with the same hashes, 1D0h to 88h, 210h to C8h, 1A0h to 58h, 1B0h to 68h, 200h to B8h, 260h to 118h). Alternative 2 is the new shape: the store of this material, the two shared_ptr releases and the name string release, then the hash and the name length 19h of entity_alphablend_nocolor. In the new shape the constructor builds the materials in another order than the members lie, but entity_alphablend is still built right before entity_alphablend_nocolor. The range window now starts at 80h: two independent facts show the value is right (the uniform -148h shift of the other materials of the same constructor, and the build order of the two materials), and the old lower bound was only a window around the old values. Class: real code change (layout, constructor restructure). What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the value is 98h (1E0h on 1.26.65.1): the class lost 148h bytes of members before the materials. The constructor builds the string view on the stack as in the third alternative, but the frame is smaller, so the temporaries use 8-bit displacements; recipe 0 has a fourth alternative for that form. Evidence from 1.26.65.1: (1) both constructors (found by the string entity_alphablend_nocolor) load the hash of entity_alphablend (B6D69B17EEBE1A1E) and store the material at 1E0h before and at 98h now, right before entity_alphablend_nocolor (hash 3077ACCED018F809) at 1F0h and 0A8h; (2) every other material built with the same hash in both constructors moved by the same -148h (hash E8FB62EA25538B67 210h to 0C8h, C96F53FDF10615F2 1A0h to 58h, 46C7468484AFF24E 1B0h to 68h). Real code change (layout)."

  recipe {
    step "string_xref" { text = "entity_alphablend_nocolor" }
    step "pattern_any" {
      patterns   = [
        "48 89 8A ?? ?? ?? ?? 48 8B B2 ?? ?? ?? ?? 48 89 82 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 48 8B B5 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 48 8B 85 ?? ?? ?? ?? 48 83 F8 ?? 72 ?? 48 8B 4D ?? 48 8D 50 ?? 48 81 FA ?? ?? ?? ?? 72 ?? 4C 8B 41 ?? 48 83 C1 ?? 4C 29 C1 48 83 F9 ?? 0F 83 ?? ?? ?? ?? 48 83 C0 ?? 48 89 C2 4C 89 C1 E8 ?? ?? ?? ?? 48 8D 4D ?? 0F 57 C0 0F 29 85 ?? ?? ?? ?? 0F 29 45 ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 4C 8D 0D ?? ?? ?? ?? BA 19 ?? ?? ??",
        "48 89 8A ?? ?? ?? ?? 48 8B B2 ?? ?? ?? ?? 48 89 82 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 48 8B B5 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 48 8B 85 ?? ?? ?? ?? 48 83 F8 ?? 72 ?? 48 8B 8D ?? ?? ?? ?? 48 8D 50 ?? 48 81 FA ?? ?? ?? ?? 72 ?? 4C 8B 41 ?? 48 83 C1 ?? 4C 29 C1 48 83 F9 ?? 0F 83 ?? ?? ?? ?? 48 83 C0 ?? 48 89 C2 4C 89 C1 E8 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 0F 57 C0 0F 29 85 ?? ?? ?? ?? 0F 29 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 4C 8D 0D ?? ?? ?? ?? BA 19 ?? ?? ??",
        "48 89 8A ?? ?? ?? ?? 48 8B B2 ?? ?? ?? ?? 48 89 82 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 48 8B B5 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 80 BD ?? ?? ?? ?? ?? 75 ?? 48 8B 85 ?? ?? ?? ?? 48 83 F8 ?? 72 ?? 48 8B 8D ?? ?? ?? ?? 48 8D 50 ?? 48 81 FA ?? ?? ?? ?? 72 ?? 4C 8B 41 ?? 48 83 C1 ?? 4C 29 C1 48 83 F9 ?? 0F 83 ?? ?? ?? ?? 48 83 C0 ?? 48 89 C2 4C 89 C1 E8 ?? ?? ?? ?? 48 B8 ?? ?? ?? ?? ?? ?? ?? ?? 48 89 85 ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? 19 ?? ?? ??",
        "48 89 8A ?? ?? ?? ?? 48 8B B2 ?? ?? ?? ?? 48 89 82 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 48 8B B5 ?? ?? ?? ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15 ?? ?? ?? ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 40 ?? 48 89 F1 FF 15 ?? ?? ?? ?? 80 BD ?? ?? ?? ?? ?? 75 ?? 48 8B 85 ?? ?? ?? ?? 48 83 F8 ?? 72 ?? 48 8B 4D ?? 48 8D 50 ?? 48 81 FA ?? ?? ?? ?? 72 ?? 4C 8B 41 ?? 48 83 C1 ?? 4C 29 C1 48 83 F9 ?? 0F 83 ?? ?? ?? ?? 48 83 C0 ?? 48 89 C2 4C 89 C1 E8 ?? ?? ?? ?? 48 B8 ?? ?? ?? ?? ?? ?? ?? ?? 48 89 45 ?? 48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 48 C7 45 ?? 19 ?? ?? ??",
      ]
      literal_ok = [
        "0.238: name length 19h of entity_alphablend_nocolor, the material built right after this one: the other materials of the constructor have other name lengths",
        "1.247: the same name length in the 26.60 shape",
        "2.240: the same name length in the 26.70 shape (the length is a stack store of the string view, `mov qword ptr [rbp+..],19h`)",
        "3.228: the same name length in the 1.26.70.3 shape (8-bit frame displacements: `mov qword ptr [rbp+..],19h`)",
      ]
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 128
    max = 488
  }
}

entry "ItemInHandRenderer.mMatAlphaTestBlock" {
  kind     = "field"
  notes    = "Offset of the mce::MaterialPtr of the `entity_alphatest` material in ItemInHandRenderer: 78h on 1.26.70.3 and 1.26.71.1, 20h before mMatBlendBlock (entity_alphablend, 98h). The block mesher draws the opaque and cut-out passes of a full-opacity ghost with it, so a clear texel is discarded and writes no depth (the blend material writes depth for clear texels, and a cut-out quad drawn first hides what lies behind it). The ItemInHandRenderer constructor (the only function that loads entity_alphablend_nocolor; 1.26.71.1 0x5cc6b00, 1.26.70.3 0x5ca1650) builds 14 materials; for each it stores the name hash, the name pointer and the name length in a string view on the stack, calls the material lookup and stores the material pointer into the member (`mov rcx,[rbp+..]; mov rdx,[rbp+..]; mov [rdx+disp],rcx`). The 14 members on 1.26.71.1: 58h opaque_block, 68h opaque_block_color, 78h entity_alphatest, 88h item_in_hand, 98h entity_alphablend, A8h entity_alphablend_nocolor, B8h item_in_hand_entity_alphatest_color, C8h item_in_hand_multicolor_tint, D8h entity_alphatest_one_sided, E8h item_in_hand_entity_alphatest_one_sided_color, F8h entity_glint, 108h entity_alphatest_glint, 118h item_in_hand_glint, 128h entity_flat_color_line (names read from the constructor's string pointers). Both recipes start at the hash load of entity_alphatest (`mov rax,imm64`) and run over the string view stores, the lookup call and the shared_ptr copy to the member store, 74h bytes on, whose 8-bit displacement is the value. Recipe 0 keeps the name length 10h (`mov qword ptr [rbp+..],10h`): no other material of the constructor has a 16-character name. Recipe 1 keeps the name hash A4F54B100E83415h. Both search only the constructor (string_xref). Every displacement, immediate and branch byte is a wildcard but those two. Range window 40h..1E8h. New for the ghost cut-out fix (stratum plan 2026-12-20-ghost-cutout-doors-all-blocks, task 1)."

  recipe {
    step "string_xref" { text = "entity_alphablend_nocolor" }
    step "pattern" {
      bytes      = "48 B8 ?? ?? ?? ?? ?? ?? ?? ?? 48 89 45 ?? 48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 48 C7 45 ?? 10 ?? ?? ?? C6 85 ?? ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 15 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 4C 8D 45 ?? E8 ?? ?? ?? ?? 90 48 8B 85 ?? ?? ?? ?? 48 85 C0 74 ?? F0 FF 40 ?? 48 8B 85 ?? ?? ?? ?? EB ?? 31 C0 48 8B 8D ?? ?? ?? ?? 48 8B 95 ?? ?? ?? ?? 48 89 4A ??"
      offset     = 116
      literal_ok = ["29: name length 10h of entity_alphatest, the one 16-character material name of the constructor"]
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  recipe {
    step "string_xref" { text = "entity_alphablend_nocolor" }
    step "pattern" {
      bytes      = "48 B8 15 34 E8 00 B1 54 4F 0A 48 89 45 ?? 48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 48 C7 45 ?? ?? ?? ?? ?? C6 85 ?? ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 15 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 4C 8D 45 ?? E8 ?? ?? ?? ?? 90 48 8B 85 ?? ?? ?? ?? 48 85 C0 74 ?? F0 FF 40 ?? 48 8B 85 ?? ?? ?? ?? EB ?? 31 C0 48 8B 8D ?? ?? ?? ?? 48 8B 95 ?? ?? ?? ?? 48 89 4A ??"
      offset     = 116
      literal_ok = [
        "2: name hash of entity_alphatest (A4F54B100E83415h), which names the material",
        "3: name hash", "4: name hash", "5: name hash", "6: name hash", "7: name hash", "8: name hash", "9: name hash",
      ]
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 64
    max = 488
  }
}
