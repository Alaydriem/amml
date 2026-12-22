entry "BlockPipelineGraph.make" {
  kind  = "function"
  notes = "Makes the pass graph of the client block pipeline: rcx = the graph pointer out (one qword), rdx = the graph options (70h bytes; the single-block bake passes them zero but byte 7 = 1). The graph is 58h bytes from the game heap. The single-block bake (26.71 5D56F30h, 26.70 5D31A80h: it bakes one pipeline block outside the chunk builder) switches on the options' variant index (`cmp eax,2; je; cmp eax,1; je; test eax,eax; jne`) and calls this maker for index 0 (`lea rcx,[rbp+..]; lea rdx,[rbp+..]; call`). Recipe 0 is that call. Check function_start. 26.71 7B0D2F0h, 26.70 7AE78C0h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the single-block bake was compiled again (0x90-byte options, disp32 frame slots). The anchor has a second alternative: the two frame stores, the lea pair and the call of the graph maker, then the lea and call after it. Evidence from the old function: the old and the new bake line up call by call (inputs, layers, bake, destroy loop, frees) and the chunk builder calls the same BlockPipeline.bake. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "83 F8 ?? 0F 84 ?? ?? ?? ?? 83 F8 ?? 0F 84 ?? ?? ?? ?? 85 C0 0F 85 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 55 ?? E8",
        "?? ?? ?? ?? ?? 48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
      offset   = 37
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "BlockPipelineGraph.dtor" {
  kind  = "function"
  notes = "Destroys a pass graph made by BlockPipelineGraph.make: rcx = the graph; the caller then frees its 58h bytes (`mov edx,58h; mov rcx,rsi; call` the sized delete). In the single-block bake (found by the BlockPipelineGraph.make anchor) it is the call after `mov rsi,[rbp+..]; test rsi,rsi; je; mov rcx,rsi`. Recipe 0 is the anchor of BlockPipelineGraph.make, then that call in the same function. Check function_start. 26.71 17653B0h, 26.70 1740420h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the single-block bake was compiled again (0x90-byte options, disp32 frame slots). The anchor has a second alternative: the two frame stores, the lea pair and the call of the graph maker, then the lea and call after it. Evidence from the old function: the old and the new bake line up call by call (inputs, layers, bake, destroy loop, frees) and the chunk builder calls the same BlockPipeline.bake. The second step has an alternative for the disp32 frame form or the other register. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "83 F8 ?? 0F 84 ?? ?? ?? ?? 83 F8 ?? 0F 84 ?? ?? ?? ?? 85 C0 0F 85 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 55 ?? E8",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
    }
    step "pattern_any" {
      patterns = [
        "48 8B B5 ?? ?? ?? ?? 48 85 F6 74 ?? 48 89 F1 E8",
        "48 8B BD ?? ?? ?? ?? 48 85 FF 74 ?? 48 89 F9 E8",
      ]
      offset   = 15
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "BlockPipelineLayers.ctor" {
  kind  = "function"
  notes = "Builds the per-render-layer result map of the pipeline bake (an MSVC unordered_map, 40h bytes: load factor float at +0, node list head +8 and size +10h, bucket vector +18h..+28h, mask +30h, max index +38h; nodes are 190h bytes with the layer byte at +10h, the layer's mce::MeshData at +18h and a vector of 16-byte items at +178h): rcx = the map, rdx = a u32 (0), r8 = a byte. In the single-block bake it is the call after `mov dword ptr [rbp+..],0; lea rcx; lea rdx; lea r8`. Recipe 0 is the anchor of BlockPipelineGraph.make, then that call in the same function. Check function_start. 26.71 5D8E120h, 26.70 5D68C70h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the single-block bake was compiled again (0x90-byte options, disp32 frame slots). The anchor has a second alternative: the two frame stores, the lea pair and the call of the graph maker, then the lea and call after it. Evidence from the old function: the old and the new bake line up call by call (inputs, layers, bake, destroy loop, frees) and the chunk builder calls the same BlockPipeline.bake. The second step has an alternative for the disp32 frame form or the other register. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "83 F8 ?? 0F 84 ?? ?? ?? ?? 83 F8 ?? 0F 84 ?? ?? ?? ?? 85 C0 0F 85 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 55 ?? E8",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
    }
    step "pattern_any" {
      patterns = [
        "?? ?? ?? C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 4D ?? 48 8D 95 ?? ?? ?? ?? 4C 8D 85 ?? ?? ?? ?? E8",
        "C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? 4C 8D 85 ?? ?? ?? ?? E8",
      ]
      offset   = 31
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "BlockPipelineLayers.dtorList" {
  kind  = "function"
  notes = "Destroys the node list of a BlockPipelineLayers map: rcx = the map + 8 (the list); it destroys every node's MeshData and vector and frees the nodes and the head. The caller frees the bucket vector before (sized delete of +18h..+28h, then zeroes it). In the single-block bake it is the call after the bucket free (`xorps xmm0,xmm0; movups [rsi],xmm0; mov qword ptr [rsi+..],0; lea rcx,[rbp+..]; call`). Recipe 0 is the anchor of BlockPipelineGraph.make, then that call in the same function. Check function_start. 26.71 1765670h, 26.70 17406E0h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the single-block bake was compiled again (0x90-byte options, disp32 frame slots). The anchor has a second alternative: the two frame stores, the lea pair and the call of the graph maker, then the lea and call after it. Evidence from the old function: the old and the new bake line up call by call (inputs, layers, bake, destroy loop, frees) and the chunk builder calls the same BlockPipeline.bake. The second step has an alternative for the disp32 frame form or the other register. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "83 F8 ?? 0F 84 ?? ?? ?? ?? 83 F8 ?? 0F 84 ?? ?? ?? ?? 85 C0 0F 85 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 55 ?? E8",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
    }
    step "pattern_any" {
      patterns = [
        "?? ?? ?? 0F 57 C0 0F 11 06 48 C7 46 ?? ?? ?? ?? ?? 48 8D 4D ?? E8",
        "0F 57 C0 0F 11 06 48 C7 46 ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? E8",
      ]
      offset   = 21
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "BlockPipelineInputs.make" {
  kind  = "function"
  notes = "Builds the inputs of a pipeline bake: rcx = the vector out (28h-byte type-erased entries: storage at +0, mode byte at +24h, a destroy function at +18h called with the entry when it is not null), rdx = the box (six floats, min then max), r8 = the transform (16 floats), r9 = a ChunkSource (its +20h and +28h are passed to the BlockSource constructor of each region). Two entries own region objects that embed a BlockSource: the block region (slots BlockPipelineRegion.getBlockAndLight and getExtraBlock, the box minimum as the origin at +180h) and the tint region. In the single-block bake it is the call after `lea rcx; lea rdx; lea r8; mov r9,rdi`. Recipe 0 is the anchor of BlockPipelineGraph.make, then that call in the same function. Check function_start. 26.71 605EA40h, 26.70 6039590h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the single-block bake was compiled again (0x90-byte options, disp32 frame slots). The anchor has a second alternative: the two frame stores, the lea pair and the call of the graph maker, then the lea and call after it. Evidence from the old function: the old and the new bake line up call by call (inputs, layers, bake, destroy loop, frees) and the chunk builder calls the same BlockPipeline.bake. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "83 F8 ?? 0F 84 ?? ?? ?? ?? 83 F8 ?? 0F 84 ?? ?? ?? ?? 85 C0 0F 85 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 55 ?? E8",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
    }
    step "pattern" {
      bytes  = "48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? 4C 8D 85 ?? ?? ?? ?? 49 89 ?? E8"
      offset = 24
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "BlockPipeline.bake" {
  kind  = "function"
  notes = "Runs the pipeline over the inputs: rcx = a BlockPipelineLayers map (cleared first, then filled with one MeshData per render layer), rdx = the graph (BlockPipelineGraph.make), r8 = the inputs vector. Recipe 0: in the single-block bake, the call after `mov rdx,[rbp+..]; lea rcx,[rbp+..]; lea r8,[rbp+..]` (anchor of BlockPipelineGraph.make first). Recipe 1: in the chunk builder, the call after `mov r13,[rbp+..]; mov rdx,[r13+..]` (the builder's graph); `lea r8; mov rcx,rsi; call`. Two functions. Check function_start. 26.71 6062C60h, 26.70 603D7B0h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the single-block bake was compiled again (0x90-byte options, disp32 frame slots). The anchor has a second alternative: the two frame stores, the lea pair and the call of the graph maker, then the lea and call after it. Evidence from the old function: the old and the new bake line up call by call (inputs, layers, bake, destroy loop, frees) and the chunk builder calls the same BlockPipeline.bake. The second step has an alternative for the disp32 frame form or the other register. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "83 F8 ?? 0F 84 ?? ?? ?? ?? 83 F8 ?? 0F 84 ?? ?? ?? ?? 85 C0 0F 85 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 55 ?? E8",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
    }
    step "pattern_any" {
      patterns = [
        "?? ?? ?? 48 8B 95 ?? ?? ?? ?? 48 8D 4D ?? 4C 8D 85 ?? ?? ?? ?? E8",
        "48 8B 95 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 4C 8D 85 ?? ?? ?? ?? E8",
      ]
      offset   = 21
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "4C 8B AD ?? ?? ?? ?? 49 8B 95 ?? ?? ?? ?? 4C 8D 85 ?? ?? ?? ?? 48 89 F1 E8",
        "?? ?? ?? ?? ?? ?? ?? 48 8B 96 ?? ?? ?? ?? 4C 8D 85 ?? ?? ?? ?? 48 89 F9 E8",
      ]
      offset   = 24
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "BlockPipelineRegion.getBlockAndLight" {
  kind  = "vslot"
  notes = "Slot of the block region's read of a block and its brightness: rcx = the region, rdx = the 10h-byte result ({Block const*, brightness pair (2 bytes) at +8, byte +0Ah = 0, dword +0Ch = 0}, returned in rax), r8 = the position relative to the region origin. The body adds the origin (+180h) and calls BlockSource::getBlock and getBrightnessPair on the embedded BlockSource at +8. The pipeline's block gather node calls it for every position of the box: `mov rax,[rbx]; mov rax,[rax+disp]; mov rcx,rbx; mov rdx,r12; mov r8,r13; call [guard]`. Recipe 0 is that call site, the displacement as a slot. Recipe 1 is the call site of BlockPipelineRegion.getExtraBlock (in another function), its slot less 2. Range 1..8. 1 on 26.70 and 26.71. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the gather node keeps the result and position in other registers (r13, rsi), so its call site has a second alternative; the word store before it keeps it unique. The gather function lines up with the old one (120 of the masked windows near the call match). Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "?? ?? ?? ?? ?? ?? ?? 48 8B 03 48 8B 40 ?? 48 89 D9 4C 89 E2 4D 89 E8 FF 15",
        "66 89 85 ?? ?? ?? ?? 48 8B 03 48 8B 40 ?? 48 89 D9 4C 89 EA 49 89 F0 FF 15",
      ]
      offset   = 10
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  recipe {
    step "pattern" {
      bytes  = "3C ?? 0F 85 ?? ?? ?? ?? 48 8B 8D ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? 48 8B 95 ?? ?? ?? ?? FF 15"
      offset = 18
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
    step "add" { value = -2 }
  }

  check "range" {
    min = 1
    max = 8
  }
}

entry "BlockPipelineRegion.getExtraBlock" {
  kind  = "vslot"
  notes = "Slot of the block region's read of the extra (liquid) block: rcx = the region, rdx = the position relative to the region origin; the Block const* in rax. The pipeline block builder calls it for a waterlogged test: `cmp al,2; jne; mov rcx,[rbp+..]; mov rax,[rcx]; mov rax,[rax+disp]; mov rdx,[rbp+..]; call [guard]`, then compares the result's BlockType+E8h. Its body is the same code as the getBlock slot before it (only the BlockSource call differs), so no body pattern tells them apart. Recipe 0 is that call site, the displacement as a slot. Recipe 1 is the call site of BlockPipelineRegion.getBlockAndLight (in another function), its slot plus 2. Range 1..8. 3 on 26.70 and 26.71. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the gather node keeps the result and position in other registers (r13, rsi), so its call site has a second alternative; the word store before it keeps it unique. The gather function lines up with the old one (120 of the masked windows near the call match). Class: would have survived with a better recipe."

  recipe {
    step "pattern" {
      bytes  = "3C ?? 0F 85 ?? ?? ?? ?? 48 8B 8D ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? 48 8B 95 ?? ?? ?? ?? FF 15"
      offset = 18
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "?? ?? ?? ?? ?? ?? ?? 48 8B 03 48 8B 40 ?? 48 89 D9 4C 89 E2 4D 89 E8 FF 15",
        "66 89 85 ?? ?? ?? ?? 48 8B 03 48 8B 40 ?? 48 89 D9 4C 89 EA 49 89 F0 FF 15",
      ]
      offset   = 10
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
    step "add" { value = 2 }
  }

  check "range" {
    min = 1
    max = 8
  }
}

entry "BlockPipeline.keyOffset" {
  kind  = "field"
  notes = "Offset of the 32-bit key the pipeline decision hashes, in the object at BlockType.mPipelineKeyHolder: 11Ch. The single-block bake hashes its four bytes with FNV-1a (`movzx edx,byte ptr [rcx+11Ch]; mov rbx,0CBF29CE484222325h`) and looks the key up in BlockPipeline.legacySet. Recipe 0 is `mov rax,[rbp+..]; mov rax,[rax+..]; mov rcx,[rax+..]; movzx edx,byte ptr [rcx+..]; mov rbx,FNV offset basis`, the movzx displacement. Range 100h..200h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the key hash and the set lookup are in one out-of-line function now (the old leaf that the block tessellator calls for the same test; the light, layer and bake functions call it at the same places). It loads the key as a dword and compares it with -1 first. The anchor has a second alternative in that function. The offsets are the same as before. Class: real code change (an inline block moved out of line), same meaning."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "?? 4C 8D 44 24 ?? E8 ?? ?? ?? ?? 48 8B B7 ?? ?? ?? ?? 44 8B 86 ?? ?? ?? ?? 41 83 F8 ?? 74 ?? 44 89 C2 C1 EA ?? 44 89 C1 C1 E9 ??",
      ]
      offset   = 18
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 256
    max = 512
  }
}

entry "BlockType.mPipelineKeyHolder" {
  kind  = "field"
  notes = "Offset of the pointer in BlockType whose object holds the pipeline key (BlockPipeline.keyOffset): 240h. Same anchor as BlockPipeline.keyOffset: `mov rax,[rax+68h]` (Block.mBlockType), then `mov rcx,[rax+240h]`, its displacement. Range 200h..300h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the key hash and the set lookup are in one out-of-line function now (the old leaf that the block tessellator calls for the same test; the light, layer and bake functions call it at the same places). It loads the key as a dword and compares it with -1 first. The anchor has a second alternative in that function. The offsets are the same as before. Class: real code change (an inline block moved out of line), same meaning."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "?? 4C 8D 44 24 ?? E8 ?? ?? ?? ?? 48 8B B7 ?? ?? ?? ?? 44 8B 86 ?? ?? ?? ?? 41 83 F8 ?? 74 ?? 44 89 C2 C1 EA ?? 44 89 C1 C1 E9 ??",
      ]
      offset   = 11
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 512
    max = 768
  }
}

entry "BlockPipeline.legacySet" {
  kind  = "global"
  notes = "The global MSVC unordered_set<int> of pipeline keys the chunk builder still draws with tessellateInWorld (snow_layer is one): load factor at +0, list head pointer at +8, bucket vector at +18h, mask at +30h. Nodes: next +0, prev +8, key +10h. The single-block bake, after the FNV-1a of the key: `and r9,[rip+mask]; mov r10,[rip+buckets]; shl r9,4; mov rdx,[r10+r9+8]; mov r8,[rip+head]`. Recipe 0 reads the head (+8) and subtracts 8; recipe 1 reads the mask (+30h) and subtracts 30h; both from the anchor of BlockPipeline.keyOffset, then the run in the same function (the run without that anchor is in 16 functions). Check section .data. 26.71 13AA87F8h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the key hash and the set lookup are in one out-of-line function now (the old leaf that the block tessellator calls for the same test; the light, layer and bake functions call it at the same places). It loads the key as a dword and compares it with -1 first. The anchor has a second alternative in that function. The offsets are the same as before. Class: real code change (an inline block moved out of line), same meaning. The run has an alternative for the new registers; head, buckets and mask are at the same distances."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "?? 4C 8D 44 24 ?? E8 ?? ?? ?? ?? 48 8B B7 ?? ?? ?? ?? 44 8B 86 ?? ?? ?? ?? 41 83 F8 ?? 74 ?? 44 89 C2 C1 EA ?? 44 89 C1 C1 E9 ??",
      ]
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "pattern_any" {
      patterns = [
        "4C 23 0D ?? ?? ?? ?? 4C 8B 15 ?? ?? ?? ?? 49 C1 E1 ?? 4B 8B 54 0A ?? 4C 8B 05 ?? ?? ?? ??",
        "48 23 05 ?? ?? ?? ?? 4C 8B 0D ?? ?? ?? ?? 48 C1 E0 ?? 49 8B 54 01 ?? 48 8B 0D ?? ?? ?? ??",
      ]
      offset   = 23
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
    step "add" { value = -8 }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "?? 4C 8D 44 24 ?? E8 ?? ?? ?? ?? 48 8B B7 ?? ?? ?? ?? 44 8B 86 ?? ?? ?? ?? 41 83 F8 ?? 74 ?? 44 89 C2 C1 EA ?? 44 89 C1 C1 E9 ??",
      ]
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "pattern_any" {
      patterns = [
        "4C 23 0D ?? ?? ?? ?? 4C 8B 15 ?? ?? ?? ?? 49 C1 E1 ?? 4B 8B 54 0A ?? 4C 8B 05 ?? ?? ?? ??",
        "48 23 05 ?? ?? ?? ?? 4C 8B 0D ?? ?? ?? ?? 48 C1 E0 ?? 49 8B 54 01 ?? 48 8B 0D ?? ?? ?? ??",
      ]
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
    step "add" { value = -48 }
  }

  check "section" { name = ".data" }
}

entry "Block.mPipelineFlag" {
  kind  = "field"
  notes = "Offset of the byte in Block that sends a block to the client block pipeline: A1h. The decision of the single-block bake: when the key is not in BlockPipeline.legacySet, `cmp byte ptr [rcx+A1h],1; jne` (legacy path), then `mov rax,[rax+E8h]` (BlockType.mPipelineGate) and two compares with BlockPipeline.gateA and gateB. Recipe 0: anchor of BlockPipeline.keyOffset, then `cmp byte ptr [rcx+..],..; jne; mov rax,[rax+..]; cmp rax,[rip+..]; je; cmp rax,[rip+..]` in the same function, the cmp displacement. Recipe 1: the chunk builder's own test (`cmp byte ptr [r8+..],..; jne; mov r9,[r9+..]; cmp r9,[rip+..]; je; cmp r9,[rip+..]`). Range 80h..100h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): not for this build. The bool byte became a bit of a flags byte (Block.mPipelineFlagByte, Block.pipelineFlagMask), so a compare of a whole byte with 1 is wrong there. The entry takes entry_is Block.pipelineFlagShape = 0. Class: real code change (layout)."

  recipe {
    step "pattern" {
      bytes      = "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB"
      literal_ok = ["27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not", "28: FNV-1a 64 offset basis", "29: FNV-1a 64 offset basis", "30: FNV-1a 64 offset basis", "31: FNV-1a 64 offset basis", "32: FNV-1a 64 offset basis", "33: FNV-1a 64 offset basis", "34: FNV-1a 64 offset basis"]
    }
    step "pattern" { bytes = "80 B9 ?? ?? ?? ?? ?? 0F 85 ?? ?? ?? ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05" }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" { bytes = "41 80 B8 ?? ?? ?? ?? ?? 75 ?? 4D 8B 89 ?? ?? ?? ?? 4C 3B 0D ?? ?? ?? ?? 74 ?? 4C 3B 0D" }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 128
    max = 256
  }

  check "entry_is" {
    entry = "Block.pipelineFlagShape"
    value = 0
  }
}

entry "Block.pipelineFlagShape" {
  kind  = "field"
  notes = "Helper: how Block stores the client block pipeline flag. 0: a bool byte of its own that the decision compares with 1 (1.26.70.3, 1.26.71.1; Block.mPipelineFlag). 1: a bit of a flags byte that the decision tests with a mask (1.27.0.20, 1.27.0.22; Block.mPipelineFlagByte and Block.pipelineFlagMask). Recipe 0 is the decision of the single-block bake, recipe 1 the test of the chunk builder: the index of the alternative that matched. Recipe 1 does not match on 1.27.0.20. Range 0..1."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "pattern_any" {
      patterns = [
        "80 B9 ?? ?? ?? ?? ?? 0F 85 ?? ?? ?? ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05",
        "41 F6 87 ?? ?? ?? ?? ?? 0F 94 C1 08 C8 0F 84",
      ]
    }
    step "alternative" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "41 80 B8 ?? ?? ?? ?? ?? 75 ?? 4D 8B 89 ?? ?? ?? ?? 4C 3B 0D ?? ?? ?? ?? 74 ?? 4C 3B 0D",
        "E8 ?? ?? ?? ?? 90 F6 87 ?? ?? ?? ?? ?? 0F 94 C1 08 C8 74 ??",
      ]
    }
    step "alternative" {}
  }

  check "range" {
    min = 0
    max = 1
  }
}

entry "Block.mPipelineFlagByte" {
  kind  = "field"
  notes = "Offset of the flags byte in Block that holds the client block pipeline bit: A0h on 1.27.0.22. The bit is Block.pipelineFlagMask; a clear bit sends the block to the legacy path. It replaces Block.mPipelineFlag, which was a bool byte. Recipe 0: the anchor of BlockPipelineGraph.make in the single-block bake, then `test byte ptr [r15+..],..; sete cl; or al,cl; je` in the same function, the test displacement. Recipe 1: the same test in the chunk builder after its call of the legacy set lookup. Two functions. Check: range 80h..100h, entry_is Block.pipelineFlagShape = 1."

  recipe {
    step "pattern" { bytes = "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8" }
    step "pattern" { bytes = "41 F6 87 ?? ?? ?? ?? ?? 0F 94 C1 08 C8 0F 84" }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "E8 ?? ?? ?? ?? 90 F6 87 ?? ?? ?? ?? ?? 0F 94 C1 08 C8 74 ??"
      offset = 6
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 128
    max = 256
  }

  check "entry_is" {
    entry = "Block.pipelineFlagShape"
    value = 1
  }
}

entry "Block.pipelineFlagMask" {
  kind  = "field"
  notes = "The mask of the client block pipeline bit in Block.mPipelineFlagByte: 2 on 1.27.0.22. The immediate of the two tests of Block.mPipelineFlagByte, with the same recipes. Check: range 1..80h, entry_is Block.pipelineFlagShape = 1."

  recipe {
    step "pattern" { bytes = "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8" }
    step "pattern" { bytes = "41 F6 87 ?? ?? ?? ?? ?? 0F 94 C1 08 C8 0F 84" }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "E8 ?? ?? ?? ?? 90 F6 87 ?? ?? ?? ?? ?? 0F 94 C1 08 C8 74 ??"
      offset = 6
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  check "range" {
    min = 1
    max = 128
  }

  check "entry_is" {
    entry = "Block.pipelineFlagShape"
    value = 1
  }
}

entry "BlockType.mPipelineGate" {
  kind  = "field"
  notes = "Offset of the pointer in BlockType that the pipeline decision compares with BlockPipeline.gateA and gateB (a block type whose pointer is either takes the legacy path): E8h. Same two sites as Block.mPipelineFlag: the `mov rax,[rax+..]` (recipe 0) and the `mov r9,[r9+..]` (recipe 1) displacements. Range 80h..180h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the decision tests a bit of a flags byte before the gate compares (see Block.mPipelineFlagByte); the two compares with the gate pointers are the same, in the same order, at both sites. Both recipes have an alternative for the new registers; recipe 0 enters through the BlockPipelineGraph.make anchor of the same function. Class: real code change around the same reads."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "pattern_any" {
      patterns = [
        "80 B9 ?? ?? ?? ?? ?? 0F 85 ?? ?? ?? ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05",
        "?? ?? ?? ?? ?? ?? ?? ?? ?? 49 8B 47 ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05",
      ]
      offset   = 13
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "41 80 B8 ?? ?? ?? ?? ?? 75 ?? 4D 8B 89 ?? ?? ?? ?? 4C 3B 0D ?? ?? ?? ?? 74 ?? 4C 3B 0D",
        "?? ?? ?? ?? ?? ?? 48 8B 47 ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 74 ?? 48 3B 05 ?? ?? ?? ?? 75 ?? EB",
      ]
      offset   = 10
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 128
    max = 384
  }
}

entry "BlockPipeline.gateA" {
  kind  = "global"
  notes = "The first global pointer the pipeline decision compares BlockType.mPipelineGate with; the value compared is the qword at this address. Recipe 0: the single-block bake (anchor of BlockPipeline.keyOffset, then the decision run), `cmp rax,[rip+..]` after `mov rax,[rax+..]`. Recipe 1: the chunk builder, `cmp r9,[rip+..]` after `mov r9,[r9+..]`. Check section .data. 26.71 13A52C28h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the decision tests a bit of a flags byte before the gate compares (see Block.mPipelineFlagByte); the two compares with the gate pointers are the same, in the same order, at both sites. Both recipes have an alternative for the new registers; recipe 0 enters through the BlockPipelineGraph.make anchor of the same function. Class: real code change around the same reads."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "pattern_any" {
      patterns = [
        "80 B9 ?? ?? ?? ?? ?? 0F 85 ?? ?? ?? ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05",
        "?? ?? ?? ?? ?? ?? ?? ?? ?? 49 8B 47 ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05",
      ]
      offset   = 20
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "41 80 B8 ?? ?? ?? ?? ?? 75 ?? 4D 8B 89 ?? ?? ?? ?? 4C 3B 0D ?? ?? ?? ?? 74 ?? 4C 3B 0D",
        "?? ?? ?? ?? ?? ?? 48 8B 47 ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 74 ?? 48 3B 05 ?? ?? ?? ?? 75 ?? EB",
      ]
      offset   = 17
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "section" { name = ".data" }
}

entry "BlockPipeline.gateB" {
  kind  = "global"
  notes = "The second global pointer the pipeline decision compares BlockType.mPipelineGate with; the value compared is the qword at this address. The compare after BlockPipeline.gateA's, at both of its sites. Check section .data. 26.71 13A521E0h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the decision tests a bit of a flags byte before the gate compares (see Block.mPipelineFlagByte); the two compares with the gate pointers are the same, in the same order, at both sites. Both recipes have an alternative for the new registers; recipe 0 enters through the BlockPipelineGraph.make anchor of the same function. Class: real code change around the same reads."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 85 ?? ?? ?? ?? 48 8B 40 ?? 48 8B 88 ?? ?? ?? ?? 0F B6 91 ?? ?? ?? ?? 48 BB 25 23 22 84 E4 9C F2 CB",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
      literal_ok = [
        "0.27: FNV-1a 64 offset basis: the decision hashes the key; other loads of the same fields do not",
        "0.28: FNV-1a 64 offset basis",
        "0.29: FNV-1a 64 offset basis",
        "0.30: FNV-1a 64 offset basis",
        "0.31: FNV-1a 64 offset basis",
        "0.32: FNV-1a 64 offset basis",
        "0.33: FNV-1a 64 offset basis",
        "0.34: FNV-1a 64 offset basis",
      ]
    }
    step "pattern_any" {
      patterns = [
        "80 B9 ?? ?? ?? ?? ?? 0F 85 ?? ?? ?? ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05",
        "?? ?? ?? ?? ?? ?? ?? ?? ?? 49 8B 47 ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 3B 05",
      ]
      offset   = 33
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "41 80 B8 ?? ?? ?? ?? ?? 75 ?? 4D 8B 89 ?? ?? ?? ?? 4C 3B 0D ?? ?? ?? ?? 74 ?? 4C 3B 0D",
        "?? ?? ?? ?? ?? ?? 48 8B 47 ?? 48 8B 80 ?? ?? ?? ?? 48 3B 05 ?? ?? ?? ?? 74 ?? 48 3B 05 ?? ?? ?? ?? 75 ?? EB",
      ]
      offset   = 26
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "section" { name = ".data" }
}

entry "BlockSource.mChunkSource" {
  kind  = "field"
  notes = "Offset of ChunkSource& BlockSource::mChunkSource: 28h (mLevel 20h, mDimension 30h). The BlockSource constructor (Level&, Dimension&, ChunkSource&, bools) stores its flags and then the three references: `mov byte ptr [r14+1Ch],r13b; mov [r14+1Dh],r15b; mov [r14+1Eh],r12b; mov [r14+20h],rsi; mov [r14+28h],rbx; mov [r14+30h],rdi; movzx eax,word ptr [rdi+..]` (the dimension's height range). Recipe 0 is that run, the displacement of the second qword store. Range 20h..40h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the constructor clears one more byte (`mov byte ptr [r14+1Fh],0`) between the flags and the references, so the run has a second alternative. The three references are at the same offsets. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "45 88 ?? ?? 45 88 ?? ?? 45 88 ?? ?? 49 89 ?? ?? 49 89 ?? ?? 49 89 ?? ?? 0F B7 ?? ?? ?? ?? ??",
        "?? ?? ?? 45 88 ?? ?? 41 C6 ?? ?? ?? 49 89 ?? ?? 49 89 ?? ?? 49 89 ?? ?? 0F B7 ?? ?? ?? ?? ??",
      ]
      offset   = 16
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 32
    max = 64
  }
}

entry "BlockPipelineInput.regionType" {
  kind  = "field"
  notes = "The type hash of the block region in the pipeline inputs (BlockPipelineInputs.make): 6CC94552h on 26.70 and 26.71. The pipeline's block gather node walks the inputs for it: `cmp dword ptr [r8+20h],6CC94552h; setne; cmp byte ptr [r8+24h],2; mov r9,r8; je; mov r9,[r8]; test r9,r9; sete; or; je; add r8,28h` (the same walk, with other hashes, is in 39 functions). Recipe 0 is that walk with the hash kept (it tells this walk from the others), the immediate of the first cmp. Range 0..FFFFFFFFh."

  recipe {
    step "pattern" {
      bytes      = "41 81 78 ?? 52 45 C9 6C 41 0F 95 ?? 41 80 78 ?? ?? 4D 89 ?? 74 ?? 4D 8B ?? 4D 85 ?? 41 0F 94 ?? 45 08 ?? 74 ?? 49 83 C0 ??"
      literal_ok = ["4: the block region's type hash: the other walks look for other types", "5: the type hash", "6: the type hash", "7: the type hash"]
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  check "range" {
    min = 0
    max = 4294967295
  }
}

entry "BlockPipelineInput.typeAt" {
  kind  = "field"
  notes = "Offset of the type hash in a pipeline input entry: 20h. The walk of BlockPipelineInput.regionType, the displacement of its first cmp. Range 10h..40h."

  recipe {
    step "pattern" {
      bytes      = "41 81 78 ?? 52 45 C9 6C 41 0F 95 ?? 41 80 78 ?? ?? 4D 89 ?? 74 ?? 4D 8B ?? 4D 85 ?? 41 0F 94 ?? 45 08 ?? 74 ?? 49 83 C0 ??"
      literal_ok = ["4: the block region's type hash: the other walks look for other types", "5: the type hash", "6: the type hash", "7: the type hash"]
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 16
    max = 64
  }
}

entry "BlockPipelineInput.modeAt" {
  kind  = "field"
  notes = "Offset of the storage mode byte in a pipeline input entry: 24h. With the mode BlockPipelineInput.inlineMode the object pointer is the entry's first qword; with any other mode the first qword points at it. The walk of BlockPipelineInput.regionType, the displacement of `cmp byte ptr [r8+24h],2`. Range 10h..40h."

  recipe {
    step "pattern" {
      bytes      = "41 81 78 ?? 52 45 C9 6C 41 0F 95 ?? 41 80 78 ?? ?? 4D 89 ?? 74 ?? 4D 8B ?? 4D 85 ?? 41 0F 94 ?? 45 08 ?? 74 ?? 49 83 C0 ??"
      offset     = 12
      literal_ok = ["4: the block region's type hash: the other walks look for other types", "5: the type hash", "6: the type hash", "7: the type hash"]
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 16
    max = 64
  }
}

entry "BlockPipelineInput.inlineMode" {
  kind  = "field"
  notes = "The storage mode of a pipeline input entry whose object pointer is in the entry itself: 2. The walk of BlockPipelineInput.regionType, the immediate of `cmp byte ptr [r8+24h],2`. Range 0..FFh."

  recipe {
    step "pattern" {
      bytes      = "41 81 78 ?? 52 45 C9 6C 41 0F 95 ?? 41 80 78 ?? ?? 4D 89 ?? 74 ?? 4D 8B ?? 4D 85 ?? 41 0F 94 ?? 45 08 ?? 74 ?? 49 83 C0 ??"
      offset     = 12
      literal_ok = ["4: the block region's type hash: the other walks look for other types", "5: the type hash", "6: the type hash", "7: the type hash"]
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  check "range" {
    min = 0
    max = 255
  }
}

entry "BlockPipelineInput.size" {
  kind  = "field"
  notes = "The size of a pipeline input entry: 28h. The walk of BlockPipelineInput.regionType, the immediate of its `add r8,28h`. Range 18h..60h."

  recipe {
    step "pattern" {
      bytes      = "41 81 78 ?? 52 45 C9 6C 41 0F 95 ?? 41 80 78 ?? ?? 4D 89 ?? 74 ?? 4D 8B ?? 4D 85 ?? 41 0F 94 ?? 45 08 ?? 74 ?? 49 83 C0 ??"
      offset     = 37
      literal_ok = ["4: the block region's type hash: the other walks look for other types", "5: the type hash", "6: the type hash", "7: the type hash"]
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  check "range" {
    min = 24
    max = 96
  }
}

entry "BlockPipelineInput.destroyAt" {
  kind  = "field"
  notes = "Offset of the destroy function in a pipeline input entry: 18h; it is called with the entry when it is not null. The single-block bake destroys its inputs so (`mov rax,[rdi+18h]; test rax,rax; je; mov rcx,rdi; call [guard]`, rdi stepping by the entry size). Recipe 0 is the anchor of BlockPipelineGraph.make, then that run in the same function, the load displacement. Range 8h..30h. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the single-block bake was compiled again (0x90-byte options, disp32 frame slots). The anchor has a second alternative: the two frame stores, the lea pair and the call of the graph maker, then the lea and call after it. Evidence from the old function: the old and the new bake line up call by call (inputs, layers, bake, destroy loop, frees) and the chunk builder calls the same BlockPipeline.bake. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "83 F8 ?? 0F 84 ?? ?? ?? ?? 83 F8 ?? 0F 84 ?? ?? ?? ?? 85 C0 0F 85 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 55 ?? E8",
        "48 89 85 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8D 8D ?? ?? ?? ?? E8",
      ]
    }
    step "pattern" { bytes = "48 8B 47 ?? 48 85 C0 74 ?? 48 89 F9 FF 15" }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 8
    max = 48
  }
}
