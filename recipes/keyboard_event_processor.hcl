entry "KeyboardEventProcessor.feedKeyState" {
  kind      = "function"
  hooked    = true
  notes     = "void Bedrock::Input::KeyboardEventProcessor::_feedKeyState(int key, int state): the keyboard key-state feed of the 70.x builds. rcx is `this` but the body never reads it (the callers pass whatever rcx holds), edx is the virtual-key code, r8d the state (1 down, 0 up). A key of 100h or more goes to an assert (the function's __FUNCSIG__ text and the KeyboardEventProcessor.cpp path) and returns. Else it compares and stores the state in the 256-entry int key table (`changed` = old state equal to the new one), then pushes a 1Ch-byte record {state, key byte, four globals, changed byte} onto a global event vector (`add qword ptr [end],1Ch`, or a vector grow). It is the replacement of HIDControllerGameCoreDesktop.onKeyDown and .onKeyUp, which do not exist on 70.x: in 26.63 the same table and record code sat inline in HIDController::onKeyDown (state 1) and HIDController::onKeyUp (state 0), the base functions that those two overrides call. Callers on 70.26: the key-message handler of the window (WM_KEYDOWN / WM_SYSKEYDOWN give state 1 after the text-input notify, the other key messages state 0), and three focus or reset paths that loop key 0..0FFh with state 0. A hook here sees every key down and key up that reaches the game's key state, and can drop one by not calling the original; a call of the original with (any, key, 1 or 0) injects a key with no controller pointer. Recipe 0: the function that loads its own __FUNCSIG__ text `void Bedrock::Input::KeyboardEventProcessor::_feedKeyState(int, int)` (one function loads it). Recipe 1 shares no bytes with recipe 0 and anchors in the key-message handler: the key-down tail `mov edx,ebx; mov r8d,imm; jmp` followed by the key-up text-input call (`add rdi,imm; mov rcx,rdi; mov edx,ebx; call`); offset 8 is the `jmp`, its branch target is the shared `call` of the feed, and that call's branch target is the value. Every immediate, displacement and branch byte is a wildcard; the pattern ends at a call. Checks: `function_start`, and `entry_is LevelChunk.mSubChunks = 552` (the 70.x layout): 26.63 has no such function (no __FUNCSIG__ text, the code is inline in two functions), so the entry is for 70.x builds only. Evidence for 6afa4e47-dadc375797a3d31a: (1) the record push drafted from the 26.63 HIDController::onKeyDown body (`mov byte ptr [reg+18h],reg8; add qword ptr [rip+..],1Ch`) matches exactly the two 26.63 base functions HIDController::onKeyDown and ::onKeyUp, and exactly one function on 70.26, this one; the 26.63 bound `cmp key,0FFh; ja` and the table compare are here as `cmp edx,100h; jb` and `cmp [table+key*4],r8d; sete`. (2) In 26.63 HIDControllerGameCoreDesktop::onKeyDown / onKeyUp (the KeyboardEventProcessor::onKeyDown / onKeyUp overrides) pass the key to those base functions, onKeyDown after a text-input block for hardware keys; on 70.26 the key-message handler that tests the WM_KEYDOWN / WM_SYSKEYDOWN pair calls this function with state 1 and 0, and its own __FUNCSIG__ text names it a KeyboardEventProcessor member. What changed in 6afa4e47-dadc375797a3d31a: real code change (HIDController removed, key input moved into the window-message handler and this feed). Shape gate: entry_is core.codeShape = 1 (the preview shape, 1.26.70.26 and 1.27.0.20); on the release shape (1.26.65.1, 1.26.70.3) this function is not out of line and the entry is not for this build. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the guard is core.generation = 1 now. It was LevelChunk.mSubChunks = 228h, and that offset is 208h there. Class: the guard was the fault, not the entry."

  recipe {
    step "string_xref" {
      text = "void Bedrock::Input::KeyboardEventProcessor::_feedKeyState(int, int)"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "89 DA 41 B8 ?? ?? ?? ?? EB ?? 48 83 C7 ?? 48 89 F9 89 DA E8"
      offset = 8
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}

  check "entry_is" {
    entry = "core.generation"
    value = 1
  }

  check "entry_is" {
    entry = "core.codeShape"
    value = 1
  }
}

entry "KeyboardEventProcessor.onKeyDown" {
  kind  = "function"
  notes = "void KeyboardEventProcessor::onKeyDown(int key), this report's name (the exe has no symbol): the key down of the keyboard interface of the 1.26.70.3 app object, slot 1 of KeyboardEventProcessor.vtable (onKeyUp is the other slot). rcx is not read (its first use is a write), edx is the key; for a key up to FFh it compares the key table entry with 1, stores state 1 in the 256-entry key table and pushes one 1Ch-byte key event record. The 1.26.70.3 window key-message handler writes the key table and pushes the key event record inline, so no real key reaches this function (proven for the key-message path); the loader calls it to inject a key (shape `key_filter` of input.key_inject) with a null rcx. It has the body of the 1.26.65.1 base HIDController::onKeyDown without the `this` reads; on 1.26.65.1 that base function reads `this`, another meaning, so the entry is gated to the 1.26.70.3 layout (entry_is LevelChunk.mSubChunks = 552). Recipe 0 is the head (`cmp edx,imm32; ja; mov eax,edx; lea r8,[rip+..]; cmp dword ptr [r8+rax*4],imm8`), recipe 1 the record store (`mov r11d,[rip+..]; mov dword ptr [rax],1; mov [rax+..],dl; ...; mov [rax+..],cl; add qword ptr [rip+..],..`), each then function_start_of. The state byte is kept (literal_ok): it is the only difference between the two functions; the in_vtable check also tells them apart. Every other immediate, displacement and branch byte is a wildcard. Evidence from 1.26.65.1: (1) the 1.26.65.1 base onKeyDown and onKeyUp are adjacent slots 1 and 2 of one vtable and this pair are slots 1 and 2 of KeyboardEventProcessor.vtable; (2) the key event record push of the 1.26.65.1 base functions (`add qword ptr [rip+..],1Ch`, found only in those two functions there) matches in this function. Added in 6aff85c6-40f68c25bd19613b (1.26.70.3). Shape gate: entry_is core.codeShape = 0 (the release shape, 1.26.65.1 and 1.26.70.3); on the preview shape (1.26.70.26, 1.27.0.20) this function is not out of line and the entry is not for this build. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the guard is core.generation = 1 now. It was LevelChunk.mSubChunks = 228h, and that offset is 208h there. Class: the guard was the fault, not the entry."

  recipe {
    step "pattern" {
      bytes      = "81 FA ?? ?? ?? ?? 0F 87 ?? ?? ?? ?? 89 D0 4C 8D 05 ?? ?? ?? ?? 41 83 3C 80 01"
      literal_ok = ["25: the key state the function compares against and stores, 1 for down; onKeyDown and onKeyUp differ only there (1.26.70.3)"]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes      = "44 8B 1D ?? ?? ?? ?? C7 00 01 00 00 00 88 50 ?? 44 89 58 ?? 44 89 50 ?? 44 89 48 ?? 44 89 40 ?? 88 48 ?? 48 83 05"
      literal_ok = [
        "9: the key state the function compares against and stores, 1 for down; onKeyDown and onKeyUp differ only there (1.26.70.3)",
        "10: the key state the function compares against and stores, 1 for down; onKeyDown and onKeyUp differ only there (1.26.70.3)",
        "11: the key state the function compares against and stores, 1 for down; onKeyDown and onKeyUp differ only there (1.26.70.3)",
        "12: the key state the function compares against and stores, 1 for down; onKeyDown and onKeyUp differ only there (1.26.70.3)",
      ]
    }
    step "function_start_of" {}
  }

  check "function_start" {}

  check "in_vtable" {
    vtable   = "KeyboardEventProcessor.vtable"
    min_slot = 1
    max_slot = 1
  }

  check "entry_is" {
    entry = "core.generation"
    value = 1
  }

  check "entry_is" {
    entry = "core.codeShape"
    value = 0
  }
}

entry "KeyboardEventProcessor.onKeyUp" {
  kind  = "function"
  notes = "void KeyboardEventProcessor::onKeyUp(int key), this report's name (the exe has no symbol): the key up of the keyboard interface of the 1.26.70.3 app object, slot 2 of KeyboardEventProcessor.vtable (onKeyDown is the other slot). rcx is not read (its first use is a write), edx is the key; for a key up to FFh it compares the key table entry with 0, stores state 0 in the 256-entry key table and pushes one 1Ch-byte key event record. The 1.26.70.3 window key-message handler writes the key table and pushes the key event record inline, so no real key reaches this function (proven for the key-message path); the loader calls it to inject a key (shape `key_filter` of input.key_inject) with a null rcx. It has the body of the 1.26.65.1 base HIDController::onKeyUp without the `this` reads; on 1.26.65.1 that base function reads `this`, another meaning, so the entry is gated to the 1.26.70.3 layout (entry_is LevelChunk.mSubChunks = 552); recipe 1 also matches the 1.26.65.1 base onKeyUp. Recipe 0 is the head (`cmp edx,imm32; ja; mov eax,edx; lea r8,[rip+..]; cmp dword ptr [r8+rax*4],imm8`), recipe 1 the record store (`mov r11d,[rip+..]; mov dword ptr [rax],0; mov [rax+..],dl; ...; mov [rax+..],cl; add qword ptr [rip+..],..`), each then function_start_of. The state byte is kept (literal_ok): it is the only difference between the two functions; the in_vtable check also tells them apart. Every other immediate, displacement and branch byte is a wildcard. Evidence from 1.26.65.1: (1) the 1.26.65.1 base onKeyDown and onKeyUp are adjacent slots 1 and 2 of one vtable and this pair are slots 1 and 2 of KeyboardEventProcessor.vtable; (2) the key event record push of the 1.26.65.1 base functions (`add qword ptr [rip+..],1Ch`, found only in those two functions there) matches in this function, and recipe 1, the 1.26.65.1 base onKeyUp record store, matches once on 1.26.70.3, in this function. Added in 6aff85c6-40f68c25bd19613b (1.26.70.3). Shape gate: entry_is core.codeShape = 0 (the release shape, 1.26.65.1 and 1.26.70.3); on the preview shape (1.26.70.26, 1.27.0.20) this function is not out of line and the entry is not for this build. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the guard is core.generation = 1 now. It was LevelChunk.mSubChunks = 228h, and that offset is 208h there. Class: the guard was the fault, not the entry."

  recipe {
    step "pattern" {
      bytes      = "81 FA ?? ?? ?? ?? 0F 87 ?? ?? ?? ?? 89 D0 4C 8D 05 ?? ?? ?? ?? 41 83 3C 80 00"
      literal_ok = ["25: the key state the function compares against and stores, 0 for up; onKeyDown and onKeyUp differ only there (1.26.70.3)"]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes      = "44 8B 1D ?? ?? ?? ?? C7 00 00 00 00 00 88 50 ?? 44 89 58 ?? 44 89 50 ?? 44 89 48 ?? 44 89 40 ?? 88 48 ?? 48 83 05"
      literal_ok = [
        "9: the key state the function compares against and stores, 0 for up; onKeyDown and onKeyUp differ only there (1.26.70.3)",
        "10: the key state the function compares against and stores, 0 for up; onKeyDown and onKeyUp differ only there (1.26.70.3)",
        "11: the key state the function compares against and stores, 0 for up; onKeyDown and onKeyUp differ only there (1.26.70.3)",
        "12: the key state the function compares against and stores, 0 for up; onKeyDown and onKeyUp differ only there (1.26.70.3)",
      ]
    }
    step "function_start_of" {}
  }

  check "function_start" {}

  check "in_vtable" {
    vtable   = "KeyboardEventProcessor.vtable"
    min_slot = 2
    max_slot = 2
  }

  check "entry_is" {
    entry = "core.generation"
    value = 1
  }

  check "entry_is" {
    entry = "core.codeShape"
    value = 0
  }
}

entry "KeyboardEventProcessor.resetKeys" {
  kind   = "function"
  hooked = true
  notes  = "void KeyboardEventProcessor::resetKeys(), this report's name (the exe has no symbol): the 1.26.70.3 key reset. It sets each of the 256 key table entries to 0 and pushes one 1Ch-byte key up record for each, without calling the key functions; rcx is passed by its callers (`[app+0E8h]`) but not read, and there is no member clear. It is called directly from the window handlers of WM_KILLFOCUS, the deactivate path and SIZE_MINIMIZED. The loader hooks it (optional entry of the `key_filter` shape) to release the keys it holds down before the game resets them, as it hooks HIDController.resetKeys on 1.26.65.1. Recipe 0 is the loop step and test (`inc r..; add r..,imm8; cmp r..,imm32; je; cmp dword ptr [r..],imm8; sete [rsp+..]; sete al`) with the registers wildcarded; recipe 1 is the end of the record push, the loop jump and the stack cookie load (`mov rdx,[rip+..]; add rdx,imm8; mov [rip+..],rdx; jmp; mov rax,[rsp+..]; xor rax,rsp`); each then function_start_of. Every immediate, displacement and branch byte is a wildcard. Gate: recipe 0 also matches the 1.26.65.1 HIDController.resetKeys, a different entry (it reads `this` and clears a member), so this entry is gated to the 1.26.70.3 layout (entry_is LevelChunk.mSubChunks = 552). Evidence from 1.26.65.1: (1) the loop of the 1.26.65.1 HIDController.resetKeys, registers wildcarded, matches once on 1.26.70.3, in this function; (2) the 1.26.65.1 reset is one of the three writers of its key table and this function is one of the four writers of the 1.26.70.3 key table and the only one with a 0..FFh loop. Added in 6aff85c6-40f68c25bd19613b (1.26.70.3). Shape gate: entry_is core.codeShape = 0 (the release shape, 1.26.65.1 and 1.26.70.3); on the preview shape (1.26.70.26, 1.27.0.20) this function is not out of line and the entry is not for this build. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the guard is core.generation = 1 now. It was LevelChunk.mSubChunks = 228h, and that offset is 208h there. Class: the guard was the fault, not the entry."

  recipe {
    step "pattern" {
      bytes = "49 FF ?? 49 83 ?? ?? 49 81 ?? ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 41 83 ?? ?? 0F 94 44 24 ?? 0F 94 C0"
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes = "48 8B 15 ?? ?? ?? ?? 48 83 C2 ?? 48 89 15 ?? ?? ?? ?? E9 ?? ?? ?? ?? 48 8B 44 24 ?? 48 31 E0"
    }
    step "function_start_of" {}
  }

  check "function_start" {}

  check "entry_is" {
    entry = "core.generation"
    value = 1
  }

  check "entry_is" {
    entry = "core.codeShape"
    value = 0
  }
}

entry "KeyboardEventProcessor.vtable" {
  kind  = "global"
  notes = "The keyboard interface vtable of the 1.26.70.3 app object (a secondary base at +8 of the 30h-byte object that WinMain builds): slot 1 KeyboardEventProcessor.onKeyDown, slot 2 KeyboardEventProcessor.onKeyUp. WinMain stores it once (`lea rax,[rip+..]; mov [rsi+8],rax; xorps; movups [rsi+..] x2; lea rax,[rip+..]; mov [rsi],rax`, the primary vtable after it); the recipe reads the first `lea`. It exists for the in_vtable checks of the two key functions, which also confirm it: each key function is found by its own recipes and must sit in slot 1 or 2 of this table. Evidence from 1.26.65.1: (1) the 1.26.65.1 base HIDController::onKeyDown and onKeyUp, whose bodies the pair keeps, are adjacent slots 1 and 2 of one vtable there, as the pair are slots 1 and 2 of this table; (2) on 1.26.70.3 this table is the only data reference to each of the pair (`inspect xrefs`), stored once, by WinMain. Gated to the 1.26.70.3 layout (entry_is LevelChunk.mSubChunks = 552) with the entries that use it. Every displacement is a wildcard. Added in 6aff85c6-40f68c25bd19613b (1.26.70.3). Shape gate: entry_is core.codeShape = 0 (the release shape, 1.26.65.1 and 1.26.70.3); on the preview shape (1.26.70.26, 1.27.0.20) this function is not out of line and the entry is not for this build. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the guard is core.generation = 1 now. It was LevelChunk.mSubChunks = 228h, and that offset is 208h there. Class: the guard was the fault, not the entry."

  recipe {
    step "pattern" {
      bytes  = "48 8D 05 ?? ?? ?? ?? 48 89 46 ?? 66 0F 57 C0 66 0F 11 46 ?? 66 0F 11 46 ?? 48 8D 05 ?? ?? ?? ?? 48 89 06"
      offset = 0
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "section" {
    name = ".rdata"
  }

  check "entry_is" {
    entry = "core.generation"
    value = 1
  }

  check "entry_is" {
    entry = "core.codeShape"
    value = 0
  }
}
