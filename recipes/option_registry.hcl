entry "OptionRegistry.vtable" {
  kind     = "global"
  notes    = "The vtable that the OptionRegistry constructor and destructor store at this+0: the IOptionRegistry part of the options object that IClientInstance::getOptions returns (IOptionRegistry is at offset 0). The exe has no RTTI for game classes; it was first found through std RTTI (`<lambda_2>` of the OptionRegistry constructor, whose std::function impl vtable the constructor loads). On 26.51 to 1.26.65.1 the class has two bases (vtables at this+0 and this+8); from the 1.26.70 builds on it has four (this+0, +8, +10h, +18h). Slot 0 is the destructor. Two independent recipes in two functions; the check is section .rdata. Recipe 0 is the destructor head, `mov edi,edx; mov rsi,rcx; lea rax,[rip+..]; mov [rcx],rax; lea rax,[rip+..]; mov [rcx+8],rax; ...` then the member release (`mov rcx,[rcx+..]; mov qword ptr [rsi+..],0; test rcx,rcx; je; mov rax,[rcx]; mov rax,[rax]; mov edx,1; call [guard]`), offset 5 (the first `lea`), read as the RIP target: alternative 0 has the four stores (1.26.70.3, 1.27.0.20), alternative 1 the two stores (1.26.65.1). Recipe 1 is the constructor at the second run of vtable stores, offset 40 (the first `lea` of that run), read as the RIP target: alternative 0 (26.51 to 1.26.65.1) the copy of the shared_ptr argument (`cmp qword ptr [rdi+..],0; je; mov rax,[rdi]; mov [r14+..],rax; mov rax,[rdi+..]; mov [r14+..],rax; lock inc dword ptr [rax+..]`), the bool store, two vtable stores and a `movups`; alternative 1 (1.26.70.3) the `movups` that clears the shared_ptr, the same copy, then the first two of the four vtable stores and the third `lea`; alternative 2 (1.27.0.20) 40 leading wildcards (so that the `lea` is also 40 bytes in, without running past the call of the allocation-failure path before it), then the four vtable stores through the object pointer reloaded from the frame (`mov r9,[rbp+..]; mov [r9],rax; ...; xorps; movups [r9+..]`). Each alternative matches once on its own builds and 0 times on the others. Every immediate, displacement and branch byte is a wildcard. It exists so `slot_of` has a vtable to read. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the constructor copies the shared_ptr before a loop that allocates two 80h-byte objects, and stores the second run of vtables after the loop through a reloaded pointer, so neither old constructor alternative matched; the destructor is unchanged. Evidence on 1.27.0.20, from the 1.26.70.3 constructor and destructor: (1) the destructor head drafted on 1.26.70.3 matches once on 1.27.0.20, and slot 0 of the table its first `lea` loads is that destructor, as on 1.26.70.3; (2) the 1.26.70.3 constructor's member stores after the second vtable run (`movups` x2, `mov qword ptr [..],0Fh`, `mov byte ptr [..],0`, `mov [..],bl`, `mov rax,8000000000000000h`) follow the second vtable run of one 1.27.0.20 function, and the table has exactly two code references (that constructor and the destructor), as on 1.26.70.3. Would have survived with a better recipe (the destructor recipe survives)."

  recipe {
    step "pattern_any" {
      patterns = [
        "89 D7 48 89 CE 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8D 05 ?? ?? ?? ?? 48 89 41 ?? 48 8D 05 ?? ?? ?? ?? 48 89 41 ?? 48 8D 05 ?? ?? ?? ?? 48 89 41 ?? 48 8B 89 ?? ?? ?? ?? 48 C7 86 ?? ?? ?? ?? ?? ?? ?? ?? 48 85 C9 74 ?? 48 8B 01 48 8B 00 BA ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 4C 8B B6",
        "89 D7 48 89 CE 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8D 05 ?? ?? ?? ?? 48 89 41 ?? 48 8B 89 ?? ?? ?? ?? 48 C7 86 ?? ?? ?? ?? ?? ?? ?? ??",
      ]
      offset = 5
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 83 7F ?? ?? 74 ?? 48 8B 07 49 89 86 ?? ?? ?? ?? 48 8B 47 ?? 49 89 86 ?? ?? ?? ?? F0 FF 40 ?? 41 C6 86 ?? ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 49 89 06 48 8D 05 ?? ?? ?? ?? 49 89 46 ?? 41 0F 11 86",
        "41 0F 11 86 ?? ?? ?? ?? 48 83 7F ?? ?? 74 ?? 48 8B 07 49 89 86 ?? ?? ?? ?? 48 8B 47 ?? 49 89 86 ?? ?? ?? ?? F0 FF 40 ?? 48 8D 05 ?? ?? ?? ?? 49 89 06 48 8D 05 ?? ?? ?? ?? 49 89 46 ?? 48 8D 05",
        "?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 4C 8B 8D ?? ?? ?? ?? 49 89 01 48 8D 05 ?? ?? ?? ?? 49 89 41 ?? 48 8D 05 ?? ?? ?? ?? 49 89 41 ?? 48 8D 05 ?? ?? ?? ?? 49 89 41 ?? 0F 57 C0 41 0F 11 81",
      ]
      offset = 40
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "section" {
    name = ".rdata"
  }
}

entry "OptionRegistry.getEffectiveMaxFramerateOption" {
  kind     = "vslot"
  notes    = "Slot of Option* IOptionRegistry::getEffectiveMaxFramerateOption() (the non-const form) in the OptionRegistry.vtable global: 341 in 26.51, 339 in 26.60. The const form is the slot before it (340, 338); MSVC puts the const overload first. The function returns a gsl::not_null<Option*> through a hidden out pointer: rcx = the registry, rdx = the out pointer (8 bytes, the Option*); it returns rax = rdx. Body: a self virtual call (`call [rax+68h]`), `cmp al,2; sete r8b; or r8d,0F6h` (option id 0F6h or 0F7h), then `get(id)` (slot 27, vtable offset 0D8h) into the same out pointer. The const twin calls slot 1 (`mov rax,[rax+8]`, a disp8 form) at that place, so the disp32 form of the last `mov rax,[rax+disp]` tells the two apart without a kept byte. Recipe 0 is that body (`mov rsi,rdx; mov rdi,rcx; mov rax,[rcx]; mov rax,[rax+disp8]; call [guard]; xor r8d,r8d; cmp al,imm; sete r8b; or r8d,imm32; mov rax,[rdi]; mov rax,[rax+disp32]`), then `function_start_of` and `slot_of` OptionRegistry.vtable. Recipe 1 is a call site in a function that registers a value-changed listener on the option: `mov rsi,rcx; mov r14,[rcx]; mov rcx,[r14+member]; mov rax,[rcx]; mov rax,[rax+disp]; mov rdi,rbp; mov rdx,rdi; call [guard]; mov rbx,[rbp+..]; mov rax,[rsi+..]; lea rcx,[rip+..]` (0x941f60 in 26.51, 0x65c5b60 in 26.60); it reads the displacement at offset 16 and turns it into a slot. The two recipes are in two functions. Every immediate, displacement and branch byte is a wildcard. Both are unique in both exes and agree. The range check is a window around the two values. Values: slot 341 in 26.51 (0x2113e20), 339 in 26.60 (0x5b6cdc0). What changed in 26.60: the slot moved down by two, and the body ends with a tail jump (`jmp r9`) instead of a call. What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): slot 330 (14Ah), nine below 26.63; the body of the getter is unchanged (recipe 0 still matches once). The call site of recipe 1 keeps its shape (`mov rsi,rcx; mov r15,[rcx]; mov rcx,[r15+..]; mov rax,[rcx]; mov rax,[rax+disp]; lea rdi,[rbp+..]; mov rdx,rdi; call`) but uses r15 and `lea rdi,[rbp+..]` instead of r14 and `mov rdi,rbp`, so recipe 1 is a pattern_any with one alternative per shape. Evidence: (1) recipe 0 is the body pattern drafted from the old getter, then its slot in the OptionRegistry vtable (330); (2) the call site found again from the old one reads the displacement 0A50h (slot 330) and reaches the same slot, and its tail matches the old function (`mov rax,[rsi+8]; lea rcx,[rip+..]; mov [rbp-50h],rcx; mov [rbp-48h],rax; lea r8,[rbp-50h]; mov rcx,[r14+8]; add rcx,78h`). The range check 330..350 holds the new value at its lower edge. Class: would have survived with a better recipe."

  recipe {
    step "pattern" {
      bytes = "48 89 D6 48 89 CF 48 8B 01 48 8B 40 ?? FF 15 ?? ?? ?? ?? 45 31 C0 3C ?? 41 0F 94 C0 41 81 C8 ?? ?? ?? ?? 48 8B 07 48 8B 80"
    }
    step "function_start_of" {}
    step "slot_of" { vtable = "OptionRegistry.vtable" }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 89 CE 4C 8B 31 49 8B 8E ?? ?? ?? ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 89 EF 48 89 FA FF 15 ?? ?? ?? ?? 48 8B 5D ?? 48 8B 46 ?? 48 8D 0D",
        "48 89 CE 4C 8B 39 49 8B 8F ?? ?? ?? ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 7D ?? 48 89 FA FF 15 ?? ?? ?? ?? 4C 8B 75 ?? 48 8B 46 ?? 48 8D 0D",
      ]
      offset = 16
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
    step "displacement_to_slot" {}
  }

  check "range" {
    min = 330
    max = 350
  }
}

entry "OptionRegistry.getIfValid" {
  kind     = "vslot"
  notes    = "Slot of std::optional<Option*> IOptionRegistry::getIfValid(OptionID) (the non-const form) in the OptionRegistry.vtable global: 29 in both builds. Slot 26 is isValidOption, 27 get(OptionID) (a not_null<Option*>), 28 the const getIfValid, 29 this one. The optional comes back through a hidden out pointer: rcx = the registry, rdx = the out pointer (16 bytes: the Option* at +0, the engaged flag at +8), r8d = the option id; it returns rax = rdx. Ids above 335h (26.51) or 338h (26.60) give an empty optional. Body: `isValidOption(id)` (slot 26), then `get(id)` (slot 27, vtable offset 0D8h) into the out pointer, and the flag. The const twin calls slot 1 (`mov rax,[rax+8]`, a disp8 form) at that place, so the disp32 form of that `mov` tells the two apart without a kept byte. Recipe 0 is that body (`mov edi,r8d; mov rsi,rdx; mov rbx,rcx; mov rax,[rcx]; mov rax,[rax+disp32]; mov edx,r8d; call [guard]; test al,al; je; mov rax,[rbx]; mov rax,[rax+disp32]; mov rcx,rbx; mov rdx,rsi; mov r8d,edi; call [guard]`), then `function_start_of` and `slot_of` OptionRegistry.vtable. Recipe 1 is a call site in a game function that sets an IntOption (IntOption.set) and then asks for another option: `mov r8b,imm; call <IntOption::set>; mov rax,[rsi]; mov rax,[rax+disp]; lea rdx,[rbp+..]; mov rcx,rsi; mov r8d,imm; call [guard]; cmp byte ptr [rbp+..],imm; jne rel32`. 26.60 puts a `nop` after each call and uses a 32-bit frame offset, so the recipe is a `pattern_any` with one alternative for each form; the 26.51 alternative starts with one wildcard so that the `mov rax,[rax+disp]` is at offset 12 in both. It reads that displacement and turns it into a slot. The two recipes are in two functions. Every immediate, displacement and branch byte is a wildcard. Both are unique in both exes and agree. The range check is a window around slot 29. Values: slot 29 in 26.51 (0xfb4db0) and 26.60 (0x5af88a0). What changed in 26.60: nothing in this function. What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): the slot is still 29. The call site of recipe 1 (the game function that sets an IntOption and then asks for another option) has a third shape: `mov r8b,imm; call <IntOption::set>; nop; mov rax,[rsi]; mov rax,[rax+disp]; lea rdx,[rbp+disp8]; mov rcx,rsi; mov r8d,imm; call [guard]; nop; cmp byte ptr [rbp+..],imm; je`, so the pattern_any has a third alternative. Evidence: (1) recipe 0 is the body of the old getter (`mov edi,r8d; ...; call [guard]` twice), then its slot; (2) the call site calls IntOption.set (the same function as the resolved IntOption.set entry on the Preview, as the old site did on 26.63) before the virtual call. Class: would have survived with a better recipe. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the IntOption.set call is no longer next to the getIfValid call. The game function that sets the IntOption (value 3, flag 1) after a null-pointer test of the first option read now jumps over the log path (`mov edx,imm; mov r8b,imm; call <IntOption::set>; nop; jmp short`), so the virtual call is reached by two paths and the old three shapes (which need `IntOption::set; nop; mov rax,[rsi]`) find no match. The same function reads the option twice (an earlier read with a short `je`, then this one with a near `je`); the new fourth alternative anchors on the second read, after the log call: `lea r8,[rbp+..]; call <log>; nop; mov rax,[rsi]; mov rax,[rax+disp32]; lea rdx,[rbp+disp32]; mov rcx,rsi; mov r8d,imm; call [guard]; nop; cmp byte ptr [rbp+..],imm; je rel32`. It starts at the `8D` of the `lea r8` so that the `mov rax,[rax+disp]` is at offset 12 like the other alternatives; the near `je` is what tells it apart from the earlier read, which has a short `je` and the same bytes before it. Every immediate, displacement and branch byte is a wildcard; nothing is kept. It matches once on 1.27.0.20 and on none of the other builds; the other alternatives match once on theirs. Evidence from 1.26.70.03: (1) the old function that holds the site reads the options with the same two ids in the same order (a first read, then `mov edx,3; mov r8b,1; call <IntOption::set>` when the option object has no parent, then a second read), and the function on 1.27.0.20 has the same two reads and the same `mov edx,3; mov r8b,1; call` to the resolved IntOption.set entry; (2) the displacement of the second read is the same virtual offset as on the old build (slot 29), and recipe 0 gives that slot on 1.27.0.20 (the function at slot 29 of the OptionRegistry.vtable global). Class: would have survived with a better recipe (a new alternative for the changed call order)."

  recipe {
    step "pattern" {
      bytes = "44 89 C7 48 89 D6 48 89 CB 48 8B 01 48 8B 80 ?? ?? ?? ?? 44 89 C2 FF 15 ?? ?? ?? ?? 84 C0 74 ?? 48 8B 03 48 8B 80 ?? ?? ?? ?? 48 89 D9 48 89 F2 41 89 F8 FF 15"
    }
    step "function_start_of" {}
    step "slot_of" { vtable = "OptionRegistry.vtable" }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "?? 41 B0 ?? E8 ?? ?? ?? ?? 48 8B 06 48 8B 80 ?? ?? ?? ?? 48 8D 55 ?? 48 89 F1 41 B8 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 80 7D ?? ?? 0F 85",
        "41 B0 ?? E8 ?? ?? ?? ?? 90 48 8B 06 48 8B 80 ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? 48 89 F1 41 B8 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 90 80 BD ?? ?? ?? ?? ?? 0F 85",
        "41 B0 ?? E8 ?? ?? ?? ?? 90 48 8B 06 48 8B 80 ?? ?? ?? ?? 48 8D 55 ?? 48 89 F1 41 B8 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 90 80 7D ?? ?? 0F 84",
        "8D 45 ?? E8 ?? ?? ?? ?? 90 48 8B 06 48 8B 80 ?? ?? ?? ?? 48 8D 95 ?? ?? ?? ?? 48 89 F1 41 B8 ?? ?? ?? ?? FF 15 ?? ?? ?? ?? 90 80 BD ?? ?? ?? ?? ?? 0F 84",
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
    min = 24
    max = 34
  }
}
