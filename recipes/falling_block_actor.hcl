entry "FallingBlockActor.normalTick" {
  kind   = "function"
  hooked = true
  notes  = "void FallingBlockActor::normalTick(this, ctx): the per-entity body of FallingBlockNormalTickSystem (system registration loads the string FallingBlockNormalTickSystem; its slot 5 runs an EnTT view and a stub that returns when actor+289h is set and else jumps here with rdx = ctx). It applies gravity -0.04 and drag 0.98, and on landing places the block through BlockType slot 70 and sets the landed state (FallingBlockActor.mLandState) to 1; the actor is removed on the third tick after that. 0x38c61a0 on 26.63 (6aed1906-b127418e74d2f2f9), 0x5c35a20 on 26.70.26. Recipe 0 anchors the landing store run (`mov dword [rsi+state],1; mov rax,[rsi+statevector]; mov dword [rax+..],0; mov qword [rax+..],0; mov dword [rsi+counter],0`), every displacement and immediate wildcarded, then function_start_of. Recipe 1 anchors the Time limit test (`mov eax,[rsi+time]; cmp eax,imm32; jl`, the 600-tick drop limit) with every field wildcarded, then function_start_of. The two anchors share no bytes. Both match once on 26.63 and 26.70.26. Found for the sand-dupe probe (docs/findings/sand-dupe). What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the Time limit test is the same (`mov eax,[rsi+3F4h]; cmp eax,259h; jl`), but the frame slot that holds the level pointer after the jump is read with a 32-bit displacement (`mov rcx,[rbp+88h]`, bytes 48 8B 8D) instead of an 8-bit one (48 8B 4D). Recipe 1 is now a pattern_any with both shapes after the same anchor; the old alternative still gives the value on 1.26.65.1. Class: would have survived with a better recipe."

  recipe {
    step "pattern" { bytes = "C7 86 ?? ?? ?? ?? ?? ?? ?? ?? 48 8B 86 ?? ?? ?? ?? C7 40 ?? ?? ?? ?? ?? 48 C7 40 ?? ?? ?? ?? ?? C7 86 ?? ?? ?? ??" }
    step "function_start_of" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "8B 86 ?? ?? ?? ?? 3D ?? ?? ?? ?? 0F 8C ?? ?? ?? ?? 48 8B 4D ?? 48 8B 01 48 8B 40 ??",
        "8B 86 ?? ?? ?? ?? 3D ?? ?? ?? ?? 0F 8C ?? ?? ?? ?? 48 8B 8D ?? ?? ?? ?? 48 8B 01 48 8B 40 ??",
      ]
    }
    step "function_start_of" {}
  }

  check "function_start" {}
}

entry "FallingBlockActor.mLandState" {
  kind  = "field"
  notes = "Offset of the landed state (int) in FallingBlockActor: 0 falling, 1 landed (the block is placed; the actor is removed on the third tick after). Not saved by addAdditionalSaveData. 3D4h on 26.63 and 26.70.26. Recipe 0 reads the displacement of the `mov dword [rsi+disp],1` that starts the landing store run in normalTick (the same anchor as FallingBlockActor.normalTick recipe 0). Recipe 1 reads the first `mov qword [rdi+disp],0` after the vptr store in the constructor (`lea rax,[rip+vtable]; mov [rdi],rax; mov byte [rdi+..],..; mov qword [rdi+state],0`), every field wildcarded; that store clears the state and the counter after it. Range 300h..500h."

  recipe {
    step "pattern" { bytes = "C7 86 ?? ?? ?? ?? ?? ?? ?? ?? 48 8B 86 ?? ?? ?? ?? C7 40 ?? ?? ?? ?? ?? 48 C7 40 ?? ?? ?? ?? ?? C7 86 ?? ?? ?? ??" }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "48 8D 05 ?? ?? ?? ?? 48 89 07 C6 87 ?? ?? ?? ?? ?? 48 C7 87 ?? ?? ?? ?? ?? ?? ?? ?? 48 C7 87 ?? ?? ?? ??"
      offset = 17
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 768
    max = 1280
  }
}

entry "FallingBlockActor.mTime" {
  kind  = "field"
  notes = "Offset of Time (int, ticks alive) in FallingBlockActor. addAdditionalSaveData writes it as a byte tag `Time`; readAdditionalSaveData reads it back from that byte. 3DCh on 26.63. Recipe 0 reads the memory operand of the `mov eax,[rsi+disp]` before the 600-tick limit test in normalTick (the FallingBlockActor.normalTick recipe 1 anchor). Recipe 1 reads the final `mov [rsi+disp],eax` of readAdditionalSaveData, after the word store of the Data tag and the byte read of Time (the FallingBlockActor.readAdditionalSaveData recipe 0 anchor, offset 54). Range 300h..500h. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): recipe 0 is now a pattern_any. The anchor is the same Time limit test (`mov eax,[rsi+disp]; cmp eax,imm; jl`), and the second alternative reads the frame slot after the jump with a 32-bit displacement (`mov rcx,[rbp+..]`, 48 8B 8D) instead of an 8-bit one (48 8B 4D). Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "8B 86 ?? ?? ?? ?? 3D ?? ?? ?? ?? 0F 8C ?? ?? ?? ?? 48 8B 4D ?? 48 8B 01 48 8B 40 ??",
        "8B 86 ?? ?? ?? ?? 3D ?? ?? ?? ?? 0F 8C ?? ?? ?? ?? 48 8B 8D ?? ?? ?? ?? 48 8B 01 48 8B 40 ??",
      ]
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "66 89 86 ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 48 89 44 24 ?? 48 C7 44 24 ?? ?? ?? ?? ?? 48 8D 54 24 ?? 48 89 F9 E8 ?? ?? ?? ?? 48 85 C0 74 ?? 0F B6 40 ?? EB ?? 31 C0 89 86"
      offset = 54
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 768
    max = 1280
  }
}

entry "FallingBlockActor.readAdditionalSaveData" {
  kind   = "function"
  hooked = true
  notes  = "void FallingBlockActor::readAdditionalSaveData(this, CompoundTag const&, DataLoadHelper&): reads Tile/Data or the FallingBlock compound, and Time (byte) into FallingBlockActor.mTime. It does not read the landed state, which the constructor sets to 0. Vtable slot 134 on 26.63, 138 on 26.70.26 (RTTI is stripped; the table is found from the constructor). 0x38c7410 on 26.63, 0x5c37480 on 26.70.26. Recipe 0 anchors the tail (`mov word [rsi+..],ax`, then the lea of the Time string, the tag lookup, the byte read and `mov [rsi+time],eax`), every field wildcarded, then function_start_of; it matches once on 26.63 and 26.70.26. Other actors read the same Tile/Data tags with near-identical code, so the anchor starts at the word store, which only this function has. Recipe 1 is the first of the three functions that load the string FallingBlock (string_xref nth 0): this function, then two later ones (0x7deacb0 and 0x7dfa740 on 26.63). It depends on link order; on a new build it can name another function, and the agreement rule then refuses the entry."

  recipe {
    step "pattern" { bytes = "66 89 86 ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 48 89 44 24 ?? 48 C7 44 24 ?? ?? ?? ?? ?? 48 8D 54 24 ?? 48 89 F9 E8 ?? ?? ?? ?? 48 85 C0 74 ?? 0F B6 40 ?? EB ?? 31 C0 89 86" }
    step "function_start_of" {}
  }

  recipe {
    step "string_xref" {
      text = "FallingBlock"
      nth  = 0
    }
  }

  check "function_start" {}
}

entry "FallingBlockActor.addAdditionalSaveData" {
  kind   = "function"
  hooked = true
  notes  = "void FallingBlockActor::addAdditionalSaveData(this, CompoundTag&): writes the FallingBlock compound and Time as a byte. It does not write the landed state. Vtable slot 135 on 26.63, 139 on 26.70.26. 0x38c72f0 on 26.63, 0x5c372e0 on 26.70.26. Recipe 0 anchors the inline tag name FallingBlock (`movabs rax,'FallingB'`), then function_start_of; it matches once on 26.63 and 26.70.26. Recipe 1 anchors the inline tag name Time (`mov dword [rsp+..],'Time'` after the two size stores, then `lea rdx; mov rcx,rsi; call`), then function_start_of; it matches on 26.63 only (26.70.26 builds the string another way). The tag-name bytes are kept: they are the only thing that tells this save apart from the other actor saves of the same shape."

  recipe {
    step "pattern" {
      bytes      = "48 B8 46 61 6C 6C 69 6E 67 42"
      literal_ok = [
        "2: tag name FallingBlock, byte F: tells this save apart from other actor saves",
        "3: tag name FallingBlock, byte a",
        "4: tag name FallingBlock, byte l",
        "5: tag name FallingBlock, byte l",
        "6: tag name FallingBlock, byte i",
        "7: tag name FallingBlock, byte n",
        "8: tag name FallingBlock, byte g",
        "9: tag name FallingBlock, byte B",
      ]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes      = "48 C7 44 24 ?? ?? ?? ?? ?? 48 C7 44 24 ?? ?? ?? ?? ?? C7 44 24 ?? 54 69 6D 65 48 8D 54 24 ?? 48 89 F1 E8"
      literal_ok = [
        "22: tag name Time, byte T: tells this save apart from other saves that write a 4-byte tag",
        "23: tag name Time, byte i",
        "24: tag name Time, byte m",
        "25: tag name Time, byte e",
      ]
    }
    step "function_start_of" {}
  }

  check "function_start" {}
}
