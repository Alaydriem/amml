entry "core.operator_new" {
  kind      = "function"
  msvc_name = "??2@YAPEAX_K@Z"
  notes     = "The game's global operator new(size_t). It loads the global allocator object from a RIP-relative global, calls slot 1 of its vtable (allocate) through the CFG dispatch thunk, and on a null result for a non-zero size calls the out-of-memory handler. Found next to operator delete (reached from the sized delete thunk, the second most called target in a histogram of direct calls): it lies right before it and uses the same allocator global (0x26e810 in 26.51, 0x392920 in 26.60). The pattern is the body up to the first instruction of the out-of-memory path (`mov rcx,rsi`). Every immediate, displacement and branch byte of the patterns is a wildcard (the lint is clean on 26.51 and 26.60): the frame size, the allocator slot offset and the short branch distances. It is unique in both exes; `function_start` confirms the start. What changed in 26.60: the out-of-memory path no longer clears edx before the handler call; the pattern stops before it."

  recipe {
    step "pattern" {
      bytes = "56 48 83 EC ?? 48 89 CE 48 8B 0D ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? 48 89 F2 FF 15 ?? ?? ?? ?? 48 85 F6 74 ?? 48 85 C0 74 ?? 48 83 C4 ?? 5E C3 48 89 F1"
    }
  }

  check "function_start" {}
}

entry "core.operator_delete" {
  kind      = "function"
  msvc_name = "??3@YAXPEAX@Z"
  notes     = "The game's unsized global operator delete(void*): if the pointer is not null it loads the global allocator object from a RIP-relative global and calls slot 2 of its vtable (release) through the CFG dispatch thunk. The sized operator delete(void*, size_t) of the static runtime is only a jmp to this function and has no unwind data, so the entry takes the unsized one; the loader passes a size that this overload ignores (x64). Found as the target of that sized thunk; it lies right after operator new and uses the same allocator global. The pattern is the whole body. Every immediate, displacement and branch byte of the patterns is a wildcard (the lint is clean on 26.51 and 26.60): the frame size, the EH state constant -2, the release slot offset and the null-test branch. It is unique in both exes; `function_start` confirms the start. Checked in game by the loader's 64-byte heap round trip at load. What changed in 26.60: the null test jumps past the `nop` after the release call (+0Eh instead of +0Dh)."

  recipe {
    step "pattern" {
      bytes = "55 48 83 EC ?? 48 8D 6C 24 ?? 48 C7 45 ?? ?? ?? ?? ?? 48 89 CA 48 8B 0D ?? ?? ?? ?? 48 85 D2 74 ?? 48 8B 01 48 8B 40 ?? FF 15 ?? ?? ?? ?? 90 48 83 C4 ?? 5D C3"
    }
  }

  check "function_start" {}
}

entry "core.tls_index" {
  kind  = "global"
  notes = "The game's _tls_index (a u32 the Windows loader writes; the slot of the exe's TLS block in the gs:[58h] ThreadLocalStoragePointer array). Every thread_local access in the game reads it as `mov eax|ecx,[rip+..]; mov reg,gs:[58h]; mov reg,[reg+rax*8]`. Requested by dynamic-lighting to reach LightPropagation.tlsEmitterVector. Found by the requester (vv-hand-emitter report section 4) and checked here with inspect disasm. Recipe 0: ref LightPropagationCoordinator.propagateForMesh, call 0 (the light spread core), then the emitter vector reset `mov eax,[rip+..]; mov rcx,gs:[58h]; mov rcx,[rcx+rax*8]; lea reg,[rcx+..]; mov rax,[rcx+..]; cmp rax,[rcx+..]; je`, operand 1 rip_target. Recipe 1: ref MinecraftGame.endFrame, its thread-safe static guard `mov eax,[rip+..]; mov ecx,[rip+..]; mov rdx,gs:[58h]; mov rcx,[rdx+rcx*8]; cmp eax,[rcx+..]; mov [rbp+..],rdi`, offset 6 (the `mov ecx`), rip_target: another class and another function. Recipe 2: the spread core's init block `mov byte [rax+..],imm; lea rcx,[rip+dtor]; call`, the lea's rip_target (the TLS destructor of the emitter vector), then its first TLS load `mov eax,[rip+..]; mov rcx,gs:[58h]; mov rax,[rcx+rax*8]; mov rcx,[rax+..]`, rip_target. Every displacement, immediate and branch byte is wildcarded except the four bytes of gs:[58h] in each pattern (literal_ok, fixed by the Windows x64 ABI). Check: section .data. Values: 26.60 0x128747c8, 26.62 0x128767c8, 26.63 0x128767c8. 26.51 not looked at (out of scope). 6ae4eeee-4dd4fa7acacb4c41 (Preview 1.26.70.23): 0x18246a78 from recipes 0 and 2; recipe 1 does not run there because MinecraftGame.endFrame does not resolve on the Preview yet."

  recipe {
    step "ref" { entry = "LightPropagationCoordinator.propagateForMesh" }
    step "call" { nth = 0 }
    step "pattern" {
      bytes      = "8B 05 ?? ?? ?? ?? 65 48 8B 0C 25 58 00 00 00 48 8B 0C C1 48 8D ?? ?? ?? ?? ?? 48 8B 81 ?? ?? ?? ?? 48 3B 81 ?? ?? ?? ?? 74"
      literal_ok = ["11: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "12: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "13: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "14: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI"]
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  recipe {
    step "ref" { entry = "MinecraftGame.endFrame" }
    step "pattern" {
      bytes      = "8B 05 ?? ?? ?? ?? 8B 0D ?? ?? ?? ?? 65 48 8B 14 25 58 00 00 00 48 8B 0C CA 3B 81 ?? ?? ?? ?? 48 89 BD"
      offset     = 6
      literal_ok = ["17: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "18: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "19: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "20: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI"]
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  recipe {
    step "ref" { entry = "LightPropagationCoordinator.propagateForMesh" }
    step "call" { nth = 0 }
    step "pattern" {
      bytes  = "C6 80 ?? ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? E8"
      offset = 7
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
    step "pattern" {
      bytes      = "8B 05 ?? ?? ?? ?? 65 48 8B 0C 25 58 00 00 00 48 8B 04 C1 48 8B 88"
      literal_ok = ["11: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "12: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "13: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI", "14: gs:[58h] is the TEB slot that holds the thread-local storage array, fixed by the Windows x64 ABI"]
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "section" { name = ".data" }
}

entry "core.codeShape" {
  kind  = "field"
  notes = "Helper: which code shape this build was compiled to. The release builds and the preview builds of one game version compile the same source in two shapes, and some functions exist out of line in only one of them. 0: the release shape (1.26.65.1, 1.26.70.3): EnTT component lookups are inlined at each use (`and reg,<type hash>` and a probe loop), Player::getPlayerPermissionLevel is out of line, the map colour is inlined at each use of Block::tryGetComponent<BlockMapColorComponent>, and the window key-message handler writes the key table inline. 1: the preview shape (1.26.70.26, 1.27.0.20): component lookups call a storage lookup with the type hash in edx, the AbilitiesComponent getter is out of line and getPlayerPermissionLevel is inlined into its callers, Block::getMapColor is one out-of-line function, and KeyboardEventProcessor::_feedKeyState is out of line (1.27.0.20 has no __FUNCSIG__ text for it; the release builds have no such function). The entries that exist in only one shape take `entry_is core.codeShape = <shape>`: shape 0 Player.getPlayerPermissionLevel, Block.tryGetComponent.BlockMapColorComponent, KeyInterceptor.filterKey (inlined into the key-message handler on 1.27.0.20) and KeyboardEventProcessor.onKeyDown, .onKeyUp, .resetKeys and .vtable; shape 1 Player.getAbilitiesComponent, Block.getMapColor, BlockComponentStorage.tryGetComponent.BlockMapColorComponent and KeyboardEventProcessor.feedKeyState. Recipe 0 reads the isOperator wrapper of the player: alternative 0 (release) `mov rcx,[rcx+8]; call getPlayerPermissionLevel; cmp al,2; setge; add rsp,..; ret` (the pattern of Player.getPlayerPermissionLevel recipe 1), alternative 1 (preview) `mov rcx,[rcx+8]; lea rdx,[rsp+..]; call getAbilitiesComponent; mov rax,[rsp+..]; cmp byte ptr [rax+1],2; setge` (the pattern of Player.getAbilitiesComponent recipe 1). Recipe 1 reads the map-colour tint call, in another class: alternative 0 (release) the run of map-colour function A, `lea; mov rcx,[..]; mov rax,[rcx]; mov rax,[rax+..]; mov rdx,..; call [guard]; nop; mov ..,rax; mov ..,[..]; mov rcx,rax; call tryGetComponent` (the pattern of Block.tryGetComponent.BlockMapColorComponent recipe 0), alternative 1 (preview) the tint call in Block::getMapColor, `mov rcx,[rax]; mov r10,[rcx+8]; lea rdx,[rsp+..]; mov rcx,rax; mov r8,rbx; mov r9,rdi; mov rax,r10; call [guard]` (the pattern of Block.getMapColor recipe 0). Both recipes give the index of the alternative that matched (the `alternative` step). Each alternative matches once on the builds of its shape and 0 times on the builds of the other shape (scanned on 1.26.65.1, 1.26.70.3, 1.26.70.26 and 1.27.0.20). The kept bytes are those of the source patterns: the compare with 2 (Operator) in recipe 0; every displacement, immediate and branch byte is a wildcard. Range window 0..1. A new shape gets a new value. Evidence that the split is one build-wide shape and not one changed function: the inline form of the AbilitiesComponent lookup (`and reg,68B75D48h`) matches 24 times on 1.26.70.3 and once on each preview, and the call form (`mov edx,68B75D48h`) 16 times on 1.26.70.3 and 22 times on each preview; the 1.26.70.3 release came after the 1.26.70.26 preview and has the 1.26.65.1 shape."

  recipe {
    step "pattern_any" {
      patterns = [
        "?? 8B ?? ?? E8 ?? ?? ?? ?? 3C 02 0F 9D ?? 48 83 C4 ?? C3",
        "?? 8B ?? ?? ?? 8D ?? 24 ?? E8 ?? ?? ?? ?? ?? 8B ?? 24 ?? 80 ?? ?? 02 0F 9D",
      ]
      literal_ok = [
        "0.10: cmp al,2: PlayerPermissionLevel::Operator, tells the isOperator wrapper from other bool wrappers (1.26.65.1, 1.26.70.3)",
        "1.22: cmp byte ptr [rax+1],2: PlayerPermissionLevel::Operator, tells the isOperator wrapper from other getter-and-compare wrappers (1.26.70.26, 1.27.0.20)",
      ]
    }
    step "alternative" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "?? 8D ?? ?? 48 8B ?? ?? 48 8B 01 48 8B 40 ?? ?? 89 ?? FF 15 ?? ?? ?? ?? 90 ?? 89 ?? ?? 8B ?? ?? 48 89 C1 E8",
        "48 8B 08 4C 8B 51 ?? 48 8D 54 24 ?? 48 89 C1 49 89 D8 49 89 F9 4C 89 D0 FF 15",
      ]
    }
    step "alternative" {}
  }

  check "range" {
    min = 0
    max = 1
  }
}

entry "core.generation" {
  kind  = "field"
  notes = "Helper: 0 on the 26.6x releases, 1 on 1.26.70 and later. Entries whose form changed at 1.26.70 take entry_is core.generation = 1. They used the value 228h of LevelChunk.mSubChunks for this before, but that offset moved again in 1.27.0.22 and refused entries whose form had not changed. The value is the shape of two unrelated things that changed at 1.26.70: recipe 0 is GuiMessage.ctorShape, recipe 1 is GameMode.useItemResult. Range 0..1."

  recipe {
    step "ref" { entry = "GuiMessage.ctorShape" }
  }

  recipe {
    step "ref" { entry = "GameMode.useItemResult" }
  }

  check "range" {
    min = 0
    max = 1
  }
}