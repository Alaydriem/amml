entry "Level.getCameraPresets" {
  kind     = "vslot"
  notes    = "Slot of `CameraPresets const& Level::getCameraPresets() const` in the Level vtable: 29 in 26.51 (ILevel interface). ClientNetworkHandler keeps the level at +C0h; both the CameraInstructionPacket handler and the CameraPresetsPacket handler call this slot on it and pass the result to the camera code as the preset list (the CameraInstructionPacket path, 0x5679ad0, reads the preset vector from it: `mov rbx,[r14]; mov rcx,[r14+8]`, stride 130h; the CameraPresetsPacket path, 0x5679a30, assigns the packet's presets to it). Recipe 0 is the CameraPresetsPacket handler (0x131bc60: `mov r14,[rbp-8]; mov r15,[rbp-28h]; mov rax,[rdi]; mov rax,[rax+0E8h]; mov rcx,rdi; call`), recipe 1 the CameraInstructionPacket handler (0x131b260: `lock inc dword ptr [rax+0Ch]; mov rbx,[rbp-10h]; mov rax,[rdi]; mov rax,[rax+0E8h]; mov rcx,rdi; call`); both read the displacement as a slot. The two recipes are in two functions and share only the call shape. Every displacement, immediate and branch byte is a wildcard. The range check is a window around the slot."

  recipe {
    step "pattern" {
      bytes  = "4C 8B 75 ?? 4C 8B 7D ?? 48 8B 07 48 8B 80 ?? ?? ?? ?? 48 89 F9 FF 15"
      offset = 11
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  recipe {
    step "pattern" {
      bytes  = "F0 FF 40 ?? 48 8B 5D ?? 48 8B 07 48 8B 80 ?? ?? ?? ?? 48 89 F9 FF 15"
      offset = 11
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 10
    max = 60
  }
}

entry "Level.getSeed" {
  kind     = "vslot"
  notes    = "Slot of uint ILevel::getSeed() in the Level vtable: 134 (86h) in 26.51, 87h in 26.70 previews (ILevel header order: setTime, getSeed, getLevelSeed64). The result comes back in eax. Level has no vtable global, so both recipes are call sites whose result seeds a std::mt19937 (rax result stored, then the 6C078965h initialisation). Recipe 0 is the call `mov rcx,[rsi+20h]; mov rax,[rcx]; mov rax,[rax+disp]; call [guard]` followed by the seed-engine setup (`lea rcx,[rip+..]; mov [rbp+..],rcx; lea rcx,[rbp+..]; lea rdx,[rip+..]; mov [rbp+..],rdx; mov rdx,imm64`); a pattern_any with one alternative for a nop after the call and one without; the base register is pinned to rsi, which leaves out the same call in a sibling function (it loads the level through rax or rbx); the slot load is at offset 7. Recipe 1 is another function: `mov rsi,rcx; mov rax,[rdx]; mov rax,[rax+disp]; mov rcx,rdx; call [guard]; lea rcx,[rip+..]; mov [rbp+..],rcx; lea rcx,[rbp+..]` (the level is the second argument). Both read the displacement and turn it into a slot. Every displacement, immediate and branch byte is a wildcard. Range window 126..142. What changed in 6afa4e47-dadc375797a3d31a (1.26.70.26): the store before the call in the old recipe 0 no longer has the old register shape, so recipe 0 now starts at the level load of the rsi site; the slot moved from 86h to 87h (Level.getBiomeRegistry moved 54h to 55h the same way). Evidence on 70.26: the rsi call site of the old build (after `cmp bl,1; jne`) has one counterpart in the new build with the same following seed-engine code, and it reads displacement 438h (slot 87h); the old recipe-1 function maps to the new match of recipe 1 with the same displacement. Would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = ["48 8B 4E ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? 48 89 4D ?? 48 8D 4D ?? 48 8D 15 ?? ?? ?? ?? 48 89 55 ?? 48 BA", "48 8B 4E ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 90 48 8D 0D ?? ?? ?? ?? 48 89 4D ?? 48 8D 4D ?? 48 8D 15 ?? ?? ?? ?? 48 89 55 ?? 48 BA"]
      offset = 7
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  recipe {
    step "pattern" {
      bytes  = "48 89 CE 48 8B 02 48 8B 80 ?? ?? ?? ?? 48 89 D1 FF 15 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? 48 89 4D ?? 48 8D 4D ??"
      offset = 6
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 126
    max = 142
  }
}

entry "Level.getBiomeRegistry" {
  kind     = "vslot"
  notes    = "Slot of BiomeRegistry& ILevel::getBiomeRegistry() (the non-const overload) in the Level vtable: 84 (54h) in 26.51. The LeviLamina ILevel header declares the const overload at 84 and the non-const one at 85; MSVC places overloads in reverse, so the table holds the non-const overload at 84 and the const one at 85. The two bodies are not told apart here (both return the registry); every call site below uses the result as a mutable registry. Recipe 0 is LevelChunk::getBiome (LevelChunk.getBiome), the 2D path: `mov rcx,[rsi+50h]` (LevelChunk::mLevel), the virtual call, then the biome vector of the registry at +3B0h/+3B8h. Recipe 1 is BlockSource::getBiome(BlockPos const&): after BlockSource slot 44 (getILevel) it calls the slot on the result, then binary-searches the same biome vector. Recipe 2 is a function that loops over biome ids: `mov rcx,[r14+50h]; ...; call [guard]; movzx edx,word ptr [rdi+10h]; mov rcx,rax; call BiomeRegistry::lookupById`. All three read the displacement and turn it into a slot. They are in three functions. Every displacement, immediate and branch byte is a wildcard. The range check is a window around the known slot. What changed in 6ad79ee4-17d51891a1119914 (26.60), repaired in Plan 6c Task 8: after the call the registry members are loaded into another register. Recipe 0 is now LevelChunk.getBiome (ref) and, in it, `jmp; mov rcx,[rsi+..]; mov rax,[rcx]; mov rax,[rax+disp]; call [guard]`, offset 12 (it ends at the call). 54h on both. Class: would have survived with a pattern that ends at the call. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): recipe 2 is the same loop (the code that loops over the biome ids and reads `movss xmm0,[rax+20h]` from the lookup result), but the loop holds the owner object in rbx and not r14, so `mov rcx,[r14+50h]` is `mov rcx,[rbx+50h]` (48 8B 4B). The REX and ModRM bytes of that load are now wildcards; the offset is unchanged. The slot is 55h on this build (displacement 2A8h), 54h on 1.26.65.1 (2A0h); recipes 0 and 1 read the same value. Class: would have survived with a better recipe."

  recipe {
    step "ref" { entry = "LevelChunk.getBiome" }
    step "pattern" {
      bytes  = "E9 ?? ?? ?? ?? 48 8B 4E ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15"
      offset = 12
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  recipe {
    step "pattern" {
      bytes  = "48 8B 08 48 8B 91 ?? ?? ?? ?? 48 89 C1 48 89 D0 FF 15 ?? ?? ?? ?? 48 89 C7 48 8B 4E ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 54 24"
      offset = 3
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  recipe {
    step "pattern" {
      bytes  = "?? 8B ?? ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 0F B7 57 ?? 48 89 C1 E8 ?? ?? ?? ?? F3 0F 10 40"
      offset = 7
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 76
    max = 92
  }
}

entry "Level.getLevelSeed64" {
  kind     = "vslot"
  notes    = "Slot of LevelSeed64 ILevel::getLevelSeed64() const in the Level vtable: 135 on 26.51, the slot after Level.getSeed, 88h in 26.70 previews. The body returns the 8-byte value through a hidden pointer (rdx), so a caller passes a buffer in rdx. Recipe 0 is the call site in the LevelChunk function that builds a random engine: `mov rax,[rcx]; mov rax,[rax+disp]; lea rdx,[rbp+..]; call [guard]; (nop); mov rdx,[rbp+..]; lea rax,[rip+..]; mov [..],rax`, a pattern_any with one alternative for a nop after the call and one without. Recipe 1 is the call site in a small function that reads the seed to float state: `mov rax,[rcx]; mov rax,[rax+disp]; lea rdx,[rsp+..]; call [guard]; mov rax,[rsp+..]; mov rcx,rax; shr rcx,20h; xor ecx,eax; cmp ecx,0FFFFFFFFh` (the high word xor the low word, tested for -1), also with a nop alternative. Both read the displacement as a slot. Range window 127..143. What changed in 6afa4e47-dadc375797a3d31a (1.26.70.26): the slot moved from 87h to 88h, and the call sites have different surrounding code (a null check of Actor::mLevel and other registers), so the old patterns that started before the level load stopped matching; both recipes now start at the level vtable load. Evidence on 70.26: the old recipe-0 function (same size class, same random engine constants) and the old recipe-1 function each have one new counterpart with the same body shape that reads displacement 440h (slot 88h); Level.getSeed moved 86h to 87h the same way. Would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 48 8B 95 ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 48 89",
        "48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 90 48 8B 95 ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 48 89",
      ]
      offset = 3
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
        "48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 54 24 ?? FF 15 ?? ?? ?? ?? 48 8B 44 24 ?? 48 89 C1 48 C1 E9 ?? 31 C1 83 F9 ??",
        "48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 54 24 ?? FF 15 ?? ?? ?? ?? 90 48 8B 44 24 ?? 48 89 C1 48 C1 E9 ?? 31 C1 83 F9 ??",
      ]
      offset = 3
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 127
    max = 143
  }
}

entry "Level.getHitResult" {
  kind     = "vslot"
  notes    = "Slot of HitResult& ILevel::getHitResult() in the Level vtable: 335 on 26.51 (14Fh in the later builds). The callers read the result as a HitResult (mType at +18h, copies of 28h/1Ch/40h). Level has no vtable global, so both recipes are call sites. Recipe 0 is the consumer that reads mType and the next 16 bytes after the call (`mov rax,[rcx]; mov rax,[rax+disp]; call [guard]; nop; mov r32,[rax+18h]; movups xmm0,[rax+28h]`), a pattern_any with one alternative per register shape (44 8B for r14d, 8B for edi). Recipe 1 is a small wrapper function that takes the result and tests mType (`mov rcx,[rcx+20h]; mov rax,[rcx]; mov rax,[rax+disp]; call [guard]; mov rdi,rax; ... cmp dword ptr [rdi+18h],0 ... mov eax,[rdi+28h]`). The next function holds the same code with [rdi+34h], so the byte 28h is kept (literal_ok). Both read the displacement as a slot. Range window 327..343. What changed in 6afa4e47-dadc375797a3d31a (1.26.70.26): the old flag-test recipe and the store-pair recipe no longer match (Actor::mLevel loads now have a null check), the slot did not move (14Fh on 26.51 to 26.70). Evidence on 70.26: the old consumer function and the old wrapper function each have one new counterpart with the same body that reads displacement A78h; a third pair (old function with the pair A78h then A80h reads, the new function with the same two reads in the same order) agrees. Would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 90 44 8B ?? ?? 0F 10 40 ??",
        "48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 90 8B ?? ?? 0F 10 40 ??",
      ]
      offset = 3
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  recipe {
    step "pattern" {
      bytes  = "48 8B 49 ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 48 89 C7 48 8B 4B ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 84 C0 74 ?? 83 7F ?? ?? 74 ?? 31 C0 88 46 ?? 48 89 F0 48 83 C4 ?? 5B 5F 5E C3 8B 47 28"
      offset = 7
      literal_ok = [
        "71: mov eax,[rdi+28h]: the twin function right after it reads [rdi+34h] and holds the same code otherwise",
      ]
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 327
    max = 343
  }
}

entry "Level.getItemRegistry" {
  kind     = "vslot"
  notes    = "Slot of ItemRegistryRef ILevel::getItemRegistry() const in the Level vtable: 392 on 26.51, 18Bh in 26.70 previews. The ItemRegistryRef (a 16-byte weak_ptr) comes back through a hidden pointer in rdx and every caller then passes it to ItemRegistryRef::getCreativeItemRegistry. Level has no vtable global, so both recipes are call sites. Recipe 0 is a small function (`mov rbx,r8; mov rsi,rdx; mov rdi,rcx; mov rcx,[rcx+50h]; mov rax,[rcx]; mov rax,[rax+disp]; lea rdx,[rbp-..]; call [guard]`). Recipe 1 is a larger sibling that starts with eight pushes (`sub rsp,imm32; lea rbp,[rsp+..]; mov rsi,rcx; mov rcx,[rcx+50h]; mov rax,[rcx]; mov rax,[rax+disp]; lea rdx,[rbp+..]; call [guard]; mov byte ptr [rbp+..],0; xorps xmm0,xmm0; movups; movaps; mov rax,[rbp+..]; test rax,rax; je`). The two recipes are in two different functions. Both read the displacement as a slot. Range window 384..400. What changed in 6afa4e47-dadc375797a3d31a (1.26.70.26): the slot moved from 188h to 18Bh, and the call sites that started with a Actor::mLevel load changed shape (null check); the two recipes now anchor on the functions that load the level through [rcx+50h]. Evidence on 70.26: the old small function and the old sibling each have one new counterpart with the same body (same prologue, same weak_ptr handling) that reads displacement C58h (slot 18Bh); the function order (sizes, first site offsets) of the five consecutive callers matches across builds. Would have survived with a better recipe. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the slot is 392 (C40h), the same as 1.26.65.1. A function of another class (eight pushes, its level at [rcx+20h]) gained the call shape of recipe 0, which then matched twice; recipe 0 now starts at the frame setup of the small function (`lea rbp,[rsp+..]; mov qword ptr [rbp+..],-2`), which separates it. Evidence from 1.26.65.1: (1) the old small function has one counterpart on the new build with the same prologue (four pushes) and body, reading C40h; (2) recipe 1's sibling function matches once on each build and reads C40h, and the two functions sit next to each other in the same order on both builds. Would have survived with a better recipe. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the slot is 18Bh (395) again, as on 1.26.70.26; recipe 0 follows the displacement. Recipe 1 is now a pattern_any with two alternatives: the sibling passes the result slot with `mov rdx,rbp` (alternative 1, the ModRM byte wildcarded) instead of `lea rdx,[rbp-..]` (alternative 0); both read the displacement at offset 45, before that instruction. Evidence from 1.26.70.3: (1) the small function and the eight-push sibling each call, on both builds, the same larger function (the one with the two factory call sites reached through slot 13Dh), with `lea rdx,[rsi+14B8h]` and the multiplier 4EC4EC4EC4EC4EC5h before it in the sibling; (2) a third function that calls the factory (the one with the single factory call site) reads the same displacement just before its factory call on each build (C40h on 1.26.70.3, C58h on 1.27.0.20). Class: would have survived with a better recipe."

  recipe {
    step "pattern" {
      bytes  = "48 8D 6C 24 ?? 48 C7 45 ?? ?? ?? ?? ?? 4C 89 C3 48 89 D6 48 89 CF 48 8B 49 ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 55 ?? FF 15"
      offset = 29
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
        "55 41 57 41 56 41 55 41 54 56 57 53 48 81 EC ?? ?? ?? ?? 48 8D AC 24 ?? ?? ?? ?? 48 C7 45 ?? ?? ?? ?? ?? 48 89 CE 48 8B 49 ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 55 ?? FF 15 ?? ?? ?? ?? C6 45 ?? ?? 0F 57 C0 0F 11 45 ?? 0F 29 45 ?? 48 8B 45 ?? 48 85 C0 74 ??",
        "55 41 57 41 56 41 55 41 54 56 57 53 48 81 EC ?? ?? ?? ?? 48 8D AC 24 ?? ?? ?? ?? 48 C7 45 ?? ?? ?? ?? ?? 48 89 CE 48 8B 49 ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 89 ?? FF 15 ?? ?? ?? ?? C6 45 ?? ?? 0F 57 C0 0F 11 45 ?? 0F 29 45 ?? 48 8B 45 ?? 48 85 C0 74 ??",
      ]
      offset = 45
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 384
    max = 400
  }
}

entry "Level.isClientSide" {
  kind  = "vslot"
  notes = "Slot of the ILevel virtual whose byte the block actor factory takes as its flag on 70.26 (6afa4e47-dadc375797a3d31a): 317 (13Dh). rcx = the level; it returns a byte in al. Its body in the Level, ServerLevel and third Level vtables is `movzx eax,byte ptr [rcx+238h]; ret` (0x2fd45c0); the Level constructor copies that byte from its argument block (`movzx eax,byte ptr [rsi+141h]; mov [rcx+238h],al`, 0x2fa3601). The name is the header name of the client-side flag; no text in the exe names it. BlockActor::loadStatic calls it on its ILevel (r9) and passes the result by pointer to the factory std::function (`mov rax,[r9]; mov rax,[rax+9E8h]; mov rcx,r9; call [guard]; ...; mov [rbp+2Fh],al; ...; lea r9,[rbp+2Fh]`, 0x72cf900); the factory is VanillaBlockActorFactory.createBlockActorWithFlag (r8b). A caller of that factory passes what this slot returns for its level, as the game does. Level has no vtable global, so both recipes are call sites. Recipe 0 is the call in BlockActor.loadStatic (`mov rax,[r9]; mov rax,[rax+disp32]; mov rcx,r9; call [guard]`), offset 3. Recipe 1 is a second caller of the factory (0x45373a0): first its factory call (`mov rcx,[rip+factory]; test rcx,rcx; je; mov [rbp+..],al; mov rax,[rcx]; mov rax,[rax+10h]; mov r10,[rip+..]; mov [rsp+20h],r14; lea rdx,[rbp+..]; lea r8,[rbp+..]; lea r9,[rbp+..]; call r10`), then in the same function the level call before it (`mov r14,[rbx+..]; mov rcx,[rdi+..]; mov rax,[rcx]; mov rax,[rax+disp32]; call [guard]`), offset 11. On 6aff85c6-40f68c25bd19613b (1.26.70.3) the second caller has the level in [r12+50h] and the BlockType in r14 (`mov r14,[rdi+..]; mov rcx,[r12+..]; mov rax,[rcx]; mov rax,[rax+disp32]; call [guard]`) and passes the last argument in a register (`mov r9,r13; call r10`), so each step of recipe 1 is a pattern_any (the old shape is alternative 0, with one leading wildcard so both read the slot at offset 12). Both read the displacement as a slot. The two recipes are in two functions. Every displacement, immediate and branch byte is a wildcard. Range window 309..325. Layout gate: entry_is VanillaBlockActorFactory.createBlockActorForm = 1 (70.26); the 26.63 factory takes no flag and its callers make no such call, so this name refuses there as not for this build. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the slot is still 13Dh. Recipe 0 (the call in BlockActor.loadStatic) is unchanged. Recipe 1 has a third alternative in both steps: the second caller of the factory spills the flag byte with a 32-bit displacement (`mov [rbp+..],al` as `88 85 disp32`), stores the BlockType from rsi (`mov [rsp+20h],rsi`) and builds the flag pointer with `lea r9,[rbp+disp32]` before `call r10` (step 0); the level call before it is `mov rsi,[rsi+..]; mov rcx,[r14+..]; mov rax,[rcx]; mov rax,[rax+disp32]; call [guard]` (step 1, one leading wildcard so the displacement is still at offset 12). Evidence from 1.26.70.3: (1) BlockActor.loadStatic of that build calls the same ILevel displacement, spills the byte and passes a pointer to it to the factory, as on 1.27.0.20; (2) every other caller of the factory global (two functions on each build) takes the flag from a level call through the same displacement just before the factory call. Class: would have survived with a better recipe."

  recipe {
    step "ref" { entry = "BlockActor.loadStatic" }
    step "pattern" {
      bytes  = "49 8B 01 48 8B 80 ?? ?? ?? ?? 4C 89 C9 FF 15"
      offset = 3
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
        "48 8B 0D ?? ?? ?? ?? 48 85 C9 74 ?? 88 45 ?? 48 8B 01 48 8B 40 ?? 4C 8B 15 ?? ?? ?? ?? 4C 89 74 24 ?? 48 8D 55 ?? 4C 8D 45 ?? 4C 8D 4D ?? 41 FF D2",
        "48 8B 0D ?? ?? ?? ?? 48 85 C9 74 ?? 88 45 ?? 48 8B 01 48 8B 40 ?? 4C 8B 15 ?? ?? ?? ?? 4C 89 74 24 ?? 48 8D 55 ?? 4C 8D 45 ?? 4D 89 E9 41 FF D2",
        "48 8B 0D ?? ?? ?? ?? 48 85 C9 74 ?? 88 85 ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? 4C 8B 15 ?? ?? ?? ?? 48 89 74 24 ?? 48 8D 55 ?? 4C 8D 45 ?? 4C 8D 8D ?? ?? ?? ?? 41 FF D2",
      ]
    }
    step "pattern_any" {
      patterns = [
        "?? 4C 8B 73 ?? 48 8B 4F ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15",
        "4C 8B 77 ?? 49 8B 4C 24 ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15",
        "?? 48 8B 76 ?? 49 8B 4E ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? FF 15",
      ]
      offset = 12
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 309
    max = 325
  }

  check "entry_is" {
    entry = "VanillaBlockActorFactory.createBlockActorForm"
    value = 1
  }
}
