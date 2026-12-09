entry "LevelChunk.mSubChunks" {
  kind     = "field"
  notes    = "Offset of `mSubChunks` (std::vector<SubChunk>: begin, end, capacity) in LevelChunk: 0x140 in 26.51 (LeviLamina header sum: mRandomTickQueue 8 at 0x138, mSubChunks at 0x140). It is the one LevelChunk member that moves between the two builds, and `amml-game` reads it to select the LevelChunk mirror: 0x140 selects the 26.51 mirror, 0x1C8 the 26.60 mirror (all members after mSubChunks, the heightmaps among them, are 88h later on 26.60); any other value refuses. The members before it (mDimension 58h, mMin 60h, mMax 6Ch, mPosition 78h, mLoadState F0h) are at the same place on both builds and are not entries. Recipe 0 is LevelChunk::getBlock (LevelChunk.getBlock): `mov r9,[rcx+disp]; mov rcx,[rcx+disp+8]; sub; sar 3; imul by the inverse of 13` (the size check, end minus begin over 68h), then `imul rcx,r8,68h; mov rcx,[r9+rcx+30h]`. Recipe 1 is a client function that checks one sub-chunk: `mov rcx,[rax+disp]; imul rax,rdx,68h; movsx edx,byte ptr [rcx+rax+61h]` (SubChunk::mAbsoluteIndex), then calls SubChunk.isPlaceHolderSubChunk on it. Recipe 2 is a LevelChunk set-block function: `mov r12,[r14+disp]; mov rdx,[r14+disp+8]; ...; imul rax,rcx,68h; add r12,rax`, then a SubChunk call with the sub-chunk in rcx. All three read the displacement of the begin load. They are in three functions. Every displacement, immediate and branch byte is a wildcard. What changed in 6ad79ee4-17d51891a1119914 (26.60), repaired in Plan 6c Task 8: recipe 1 is now a pattern_any with one alternative per register shape (see SubChunk.size), ending at the isPlaceHolderSubChunk call. 140h on 26.51, 1C8h on 26.60 (LevelChunk grew before the subchunk vector). Recipe 0 matches in LevelChunk::getBlock, which is now a leaf without .pdata; the match starts at the derived value of LevelChunk.getBlock, so the lint decodes it from there. Evidence on 26.60: recipes 1 and 2 are in two functions found from the old functions and read 1C8h. Class: real code change. What changed in 6ae4eeee-4dd4fa7acacb4c41 (Preview 1.26.70.23): mSubChunks is 228h (60h later than 26.63; the same std::vector<SubChunk>, stride 68h, SubChunk::mAbsoluteIndex still at 61h, mDimension still at 58h), and a per-column word array that the set-block function reads and writes (`[chunk+column*2+disp]`) moved from 11F8h to 1288h (90h later), so members after mSubChunks moved by more than mSubChunks did and the 26.60 LevelChunk mirror does not fit this build. Each recipe got one alternative for the new shape: recipe 0 alternative 1 is LevelChunk::getBlock, which has a frame and an assert again (begin in rsi, the size-check branch near); recipe 1 alternative 2 is the client sub-chunk check, now a small function of its own with SubChunk.isPlaceHolderSubChunk inlined (`add rcx,rax; cmp dword ptr [rcx+18h],imm`); recipe 2 alternative 1 is the set-block function with its new registers (r15 the chunk, r12 the begin). Evidence on the Preview: (1) the set-block function is found from the old one by its shape: the per-column word read and store, the size check, `imul 68h; add r12,rax; mov rcx,r12; mov dl,1; mov r9,..; call` (SubChunk set-block), then a call with the chunk in rcx, then the same stack setup (`mov dword ptr [rsp+..],imm; mov byte ptr [rsp+..],1`); (2) the client sub-chunk check has the old body (ClientInstance +128h hop, the region getChunk call through vtable 140h, the 7FFh/FFEh height test, `[dimension+0C8h]`/`[dimension+0CAh]` range test, `imul 68h` and the 61h index compare). Each new alternative matches once on the Preview and 0 times on 26.51, 26.60, 26.62 and 26.63; the old alternatives match 0 times on the Preview. Class: real code change (layout)."

  recipe {
    step "pattern_any" {
      patterns = ["0F BF 42 ?? 41 89 C0 41 C1 E8 ?? 4D 0F BF C0 4C 8B 89 ?? ?? ?? ?? 48 8B 89 ?? ?? ?? ?? 4C 29 C9 48 C1 F9 ?? 49 BA ?? ?? ?? ?? ?? ?? ?? ?? 4C 0F AF D1 4D 39 C2 76 ?? 49 6B C8 ?? 49 8B 4C 09 ?? 48 85 C9 74 ?? 44 0F B6 02", "0F BF 42 ?? 41 89 C0 41 C1 E8 ?? 4D 0F BF C0 48 8B B1 ?? ?? ?? ?? 48 8B 89 ?? ?? ?? ?? 48 29 F1 48 C1 F9 ?? 49 B9 ?? ?? ?? ?? ?? ?? ?? ?? 4C 0F AF C9 4D 39 C1 0F 86 ?? ?? ?? ?? 4D 6B D0 ?? 4A 8B 4C 16 ?? 48 85 C9 0F 84 ?? ?? ?? ?? 44 0F B6 0A"]
      offset   = 15
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = ["48 8B 88 ?? ?? ?? ?? 48 6B C2 ?? 0F BE 54 01 ?? 66 41 39 D5 75 ?? 48 01 C1 E8", "48 8B 88 ?? ?? ?? ?? 49 6B C0 ?? 44 0F BE 44 01 ?? 66 44 39 C2 75 ?? 48 01 C1 E8", "48 8B 88 ?? ?? ?? ?? 48 6B C2 ?? 0F BE 54 01 ?? 66 41 39 D0 0F 85 ?? ?? ?? ?? 48 01 C1 83 79 ?? ?? 75 ??"]
      offset = 0
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = ["4D 8B A6 ?? ?? ?? ?? 49 8B 96 ?? ?? ?? ?? 4C 29 E2 48 C1 FA ?? 49 0F AF D5 48 39 CA 0F 86 ?? ?? ?? ?? 0F B6 13 C1 E2 ?? 83 E0 ?? 09 D0 44 0F B6 43 ?? 41 C1 E0 ?? 41 01 C0 48 6B C1 ?? 49 01 C4", "4D 8B A7 ?? ?? ?? ?? 4D 8B 87 ?? ?? ?? ?? 4D 29 E0 49 C1 F8 ?? 49 BA ?? ?? ?? ?? ?? ?? ?? ?? 4D 0F AF D0 4D 39 CA 0F 86 ?? ?? ?? ?? 0F B6 C9 C1 E1 ?? 83 E2 ?? 44 0F B6 C0 41 C1 E0 ?? 41 09 D0 41 01 C8 49 6B C1 ?? 49 01 C4"]
      offset   = 0
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 128
    max = 1024
  }
}

entry "LevelChunk.getBlock" {
  kind      = "function"
  msvc_name = "?getBlock@LevelChunk@@QEBAAEBVBlock@@AEBVChunkBlockPos@@@Z"
  notes     = "Block const& LevelChunk::getBlock(ChunkBlockPos const& pos) const, not virtual. ChunkBlockPos is 4 bytes: x (u8) at 0, z (u8) at 1, y (i16) at 2, with y relative to the chunk minimum. The body takes the sub-chunk index y >> 4, checks it against the size of mSubChunks (end minus begin over 68h), loads mBlocksReadPtr[0] of that sub-chunk (`imul rcx,r8,68h; mov rcx,[r9+rcx+30h]`), builds the block index (x << 8) | (z << 4) | (y & 15) and tail-jumps through slot 3 of the block storage; out of range or with no storage it returns the air block from a global. On 26.51 it has a frame (`sub rsp,28h`) and .pdata; on 26.60 (6ad79ee4-17d51891a1119914) it is a leaf without a frame and without .pdata (the assert call on the air path is gone, so the frame went with it). Recipe 0 is a pattern_any on the body from its first byte, one alternative per shape, offset 0: alternative 0 is the framed shape (`sub rsp,imm8`, then the y load, the index and the size check, the imul, the storage load and the x load); alternative 1 is the leaf shape (the same body from the y load, through the index build and `mov rax,[rcx]; mov rax,[rax+disp]; mov r8,[rip+..]; jmp r8`). Alternative 1 cannot match on 26.51 (there `add rsp,28h` sits before the jmp) and alternative 0 cannot match on 26.60 (no `sub rsp`). Recipe 1 is the only direct call, in a BlockSource set-block function: it builds a ChunkBlockPos on the stack from a BlockPos (`x & 15`, `z & 15`, `y - min`: `mov [rsp+..],dl; mov [rsp+..],al; mov [rsp+..],cx; lea rdx,[rsp+..]; mov rcx,<chunk>; call`) and passes the result on (`mov rcx,rax; mov rdx,<pos>; mov r8,rdi; mov r9,rdi; call`); it is read as a branch target. It is a pattern_any, one alternative per shape, both with the call at index 23: on 26.51 the chunk comes from r14 (`mov rcx,r14`, 3 bytes; the alternative starts 2 bytes earlier, inside `and dl,0Fh`), on 26.60 it is reloaded from the stack (`mov rcx,[rsp+..]`, 5 bytes). The source register of the position (r12 / r13) and of the chunk are wildcarded. Every displacement, immediate and branch byte is a wildcard. The check is leaf_start: 16-byte aligned, int3 padding (or a ret / jmp at the end of a .pdata range) before it, not inside the .pdata range of another function, and the target of at least one direct call. It passes on 26.51 (a .pdata start, after int3 padding, with its one caller) and on 26.60 (a leaf after int3 padding, with its one caller). Recipe 0 and recipe 1 anchor on different code (the body against its caller) in two functions. What changed in 6afa4e47-dadc375797a3d31a (70.26): the function has a frame and .pdata again: a stack cookie, range asserts on the x and z of the ChunkBlockPos (both below 16) and a call to the storage virtual (slot 3) instead of a tail jump; mSubChunks sits at 228h. Recipe 0 gets a third alternative for that shape, from the first byte (`push rsi; push rdi; push rbx; sub rsp,..; stack cookie`, then the y load, the size check and the imul, ending at the storage load): another function with the same y load and size check (a writer that tests the storage pointer at +28h) exists, so the alternative runs through the `imul; mov rcx,[rsi+r10+30h]; test rcx,rcx; je`. Recipe 1 gets a third alternative: a call site in a function that builds the ChunkBlockPos from the stack (`mov [rsp+..],al; mov [rsp+..],cl; mov [rsp+..],dx; mov rcx,r15; mov rdx,r14; call`); the function is called from 82 sites on 70.26, so the alternative must be one unique site, and the call target is read from it. The recipe 1 anchors of the older shapes are in a BlockSource function that no longer matches. Class: real code change. What changed in 6ad79ee4-17d51891a1119914 (26.60): the function became a frameless leaf without .pdata, so the old recipe 0 (body plus function_start_of) and the old check (function_start) could not pass; the caller reloads the chunk from the stack instead of r14. Class: real code change. Evidence on 26.60: (1) the old body, drafted from the 26.51 function, matches once on 26.60, at the leaf start; (2) the only call site of the 26.51 function builds the ChunkBlockPos with the same three stores and passes the result to the same 4-argument call; on 26.60 the same sequence, found from the old call site, calls the leaf, and the leaf is the only target of that call."

  recipe {
    step "pattern_any" {
      patterns = ["48 83 EC ?? 0F BF 42 ?? 41 89 C0 41 C1 E8 ?? 4D 0F BF C0 4C 8B 89 ?? ?? ?? ?? 48 8B 89 ?? ?? ?? ?? 4C 29 C9 48 C1 F9 ?? 49 BA ?? ?? ?? ?? ?? ?? ?? ?? 4C 0F AF D1 4D 39 C2 76 ?? 49 6B C8 ?? 49 8B 4C 09 ?? 48 85 C9 74 ?? 44 0F B6 02", "0F BF 42 ?? 41 89 C0 41 C1 E8 ?? 4D 0F BF C0 4C 8B 89 ?? ?? ?? ?? 48 8B 89 ?? ?? ?? ?? 4C 29 C9 48 C1 F9 ?? 49 BA ?? ?? ?? ?? ?? ?? ?? ?? 4C 0F AF D1 4D 39 C2 76 ?? 49 6B C8 ?? 49 8B 4C 09 ?? 48 85 C9 74 ?? 44 0F B6 02 41 C1 E0 ?? 83 E0 ?? 44 09 C0 0F B6 52 ?? C1 E2 ?? 01 C2 48 8B 01 48 8B 40 ?? 4C 8B 05 ?? ?? ?? ?? 49 FF E0", "56 57 53 48 83 EC ?? 48 8B 05 ?? ?? ?? ?? 48 31 E0 48 89 44 24 ?? 0F BF 42 ?? 41 89 C0 41 C1 E8 ?? 4D 0F BF C0 48 8B ?? ?? ?? ?? ?? 48 8B 89 ?? ?? ?? ?? 48 29 ?? 48 C1 F9 ?? 49 B9 ?? ?? ?? ?? ?? ?? ?? ?? 4C 0F AF C9 4D 39 C1 0F 86 ?? ?? ?? ?? 4D 6B ?? ?? 4A 8B 4C ?? ?? 48 85 C9 0F 84"]
      offset   = 0
    }
  }

  recipe {
    step "pattern_any" {
      patterns = ["E2 ?? 88 54 24 ?? 88 44 24 ?? 66 89 4C 24 ?? 48 8D 54 24 ?? 4C 89 ?? E8 ?? ?? ?? ?? 48 89 C1 4C 89 ?? 49 89 F8 49 89 F9 E8", "88 54 24 ?? 88 44 24 ?? 66 89 4C 24 ?? 48 8D 54 24 ?? 48 8B 4C 24 ?? E8 ?? ?? ?? ?? 48 89 C1 4C 89 ?? 49 89 F8 49 89 F9 E8", "?? ?? 24 ?? 88 44 24 ?? 88 4C 24 ?? 66 89 54 24 ?? 4C 89 ?? 4C 89 ?? E8 ?? ?? ?? ??"]
      offset   = 23
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "leaf_start" {}
}

entry "LevelChunk.getBiome" {
  kind     = "function"
  notes    = "Biome const& LevelChunk::getBiome(ChunkBlockPos const& pos) const: 0x32d9300 in 26.51. Signature: rcx = chunk, rdx = pointer to the 4-byte ChunkBlockPos {u8 x, u8 z, i16 y}, the result in rax. The body tests mUse3DBiomeMaps (`cmp byte ptr [rcx+10D3h],1`); the 3D path checks y >> 4 against m3dBiomeStackSize (+378h) and calls slot 3 of the sub-chunk biome storage at mBiomes.mBiomeSubchunks (+358h) with (x << 8) | (z << 4) | (y & 15); the 2D path reads m2DBiomes (+158h) and looks the id up through Level.getBiomeRegistry. Recipe 0 is the start of the body, then function_start_of. Recipe 1 is its call in BlockSource::getBiome(BlockPos const&), which builds the ChunkBlockPos on the stack (`mov [rsp+24h],r8b; mov [rsp+25h],r9b; mov [rsp+26h],cx; lea rdx,[rsp+24h]; mov rcx,rax; call; jmp`), read as a branch target. It has 20 direct calls. The recipes share no anchor bytes. Every displacement, immediate and branch byte is a wildcard. Check function_start. Grade: two recipes only."

  recipe {
    step "pattern" {
      bytes = "48 89 D7 48 89 CE 80 B9 ?? ?? ?? ?? ?? 75 ?? 0F B7 86 ?? ?? ?? ?? 48 85 C0 0F 84 ?? ?? ?? ?? 44 0F BF 47 ??"
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes  = "44 88 44 24 ?? 44 88 4C 24 ?? 66 89 4C 24 ?? 48 8D 54 24 ?? 48 89 C1 E8 ?? ?? ?? ?? E9"
      offset = 23
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "LevelChunk.mReadOnly" {
  kind  = "field"
  notes = "Offset of the read-only flag (bool) in LevelChunk. BlockSource set block (BlockSource vtable slot 100h, body 0x32ce5f0 on 26.63) gets the chunk through BlockSource slot 148h and refuses the write when this byte is 1. By the LeviLamina header order (mLightingFixupDone at 80h, mLightingTaskActive, mReadOnly) it is mReadOnly. 82h on 26.63. The recipe reads the displacement of the `cmp byte [r15+disp],1` right after the chunk call (`mov r15,rax; test rax,rax; je; cmp byte [r15+disp],imm8; jne; xor r12d,r12d`), every field wildcarded. One recipe and a range check, as a field. Matches on 26.63 only. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the flag is still at 82h. The compiler keeps the chunk pointer in r12 instead of r15, so the compare needs a SIB byte (`cmp byte ptr [r12+disp32],1` is `41 80 BC 24 disp32 imm8`). The recipe is a pattern_any of two alternatives, both at offset 8 to the compare: alternative 0 is the r15 form (1.26.70.3, 1.26.65.1) and alternative 1 is the SIB form with the register bytes of the `mov` and of the final `xor` wildcarded (1.27.0.20). The LevelChunk layout mirrors hold no member at this offset, so the mirror check has nothing to compare. Evidence on 1.27.0.20: (1) a pattern drafted from the tail of the 1.26.70.3 function (`movups xmm0,[rcx]; movaps [rbp+..],xmm0; xorps; movups [rcx],xmm0; movzx ecx,byte [rsi+8]; and cl,..; movzx edx,word [rsi+4]; sub dx,[rbx+3Ah]`) matches once on both builds and lands in the function that holds alternative 1's match; (2) the call block in the middle of the 1.26.70.3 function (`mov rcx,[rbx+20h]; mov rax,[rcx]; mov rax,[rax+disp]; call [guard]; nop; mov rcx,[rbp+..]; mov [rsp+20h],rcx; mov rcx,rbx; mov rdx,r14; mov r8,rsi; mov r9d,eax; call`) matches once on 1.26.70.3, 1.26.65.1 and 1.27.0.20, in the same function. Class: would have survived with a better recipe (register choice and encoding)."

  recipe {
    step "pattern_any" {
      patterns = [
        "49 89 C7 48 85 C0 74 ?? 41 80 BF ?? ?? ?? ?? ?? 75 ?? 45 31 E4",
        "49 89 ?? 48 85 C0 74 ?? 41 80 BC 24 ?? ?? ?? ?? ?? 75 ?? 45 31 ??",
      ]
      offset = 8
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  check "range" {
    min = 128
    max = 160
  }
}
