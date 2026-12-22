entry "DBStorage.vtable" {
  kind     = "global"
  notes    = "The primary vtable of DBStorage (no RTTI). Its slot 9 is getFullPath (`lea rax,[rcx+98h]; ret`, a leaf) and slot 19 is checkShutdownDone (DBStorage.checkShutdownDone), the LeviLamina LevelStorage header order. Recipe 0 is the DBStorage constructor (DBStorage.ctor): it saves r8 and rdx, stores this table at this+0, takes this+8, zeroes +8 to +18h and allocates the 90h-byte leveldb Options (`mov [rbp+..],r8; mov [rbp+..],rdx; lea rax,[rip+..]; mov [rcx],rax; lea rax,[rcx+8]; ...; mov edx,90h; call [guard]`). Recipe 1 is the deleting destructor: it stores the table and calls checkShutdownDone directly (`mov edi,edx; mov rsi,rcx; lea rax,[rip+..]; mov [rcx],rax; call; mov al,1; xchg [rsi+..],al`). Both read the RIP target of the lea. These are its only two references. Every displacement, immediate and branch byte is a wildcard. The section check keeps the address inside .rdata. What changed in 6ad79ee4-17d51891a1119914 (26.60), repaired in Plan 6c Task 8: the compiler now puts a nop after many calls, so an old pattern that ran past a call stopped matching. Recipe 1 is now a pattern_any with the nop alternative after the base destructor call. Recipe 0 still matched. Class: would have survived with a pattern that ends at the call. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): recipe 0 has a second alternative at the same anchor (the constructor's first stores: `mov [rbp+..],r8; mov [rbp+..],rdx; lea rax,[rip+table]; mov [rcx],rax; lea rax,[rcx+8]; mov [rbp+..],rax`). The compiler now saves a second member address (`lea rax,[rcx+18h]; mov [rbp+..],rax`), then clears two members (`movups [rcx+8],xmm0; movups [rcx+18h],xmm0`) before it saves rcx (`mov [rbp+..],rcx`), clears a third (`movups [rcx+28h],xmm0`) and loads the allocator for the 90h-byte Options. The alternative keeps the old shape ends (the saves of r8 and rdx, the table lea, the allocation call), and the table is the one recipe 1 reads. Class: real code change (extra member stores)."

  recipe {
    step "pattern_any" {
      patterns = [
        "4C 89 85 ?? ?? ?? ?? 48 89 95 ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8D 41 ?? 48 89 85 ?? ?? ?? ?? 0F 57 C0 0F 11 41 ?? 48 89 8D ?? ?? ?? ?? 48 C7 41 ?? ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? BA ?? ?? ?? ?? FF 15",
        "4C 89 85 ?? ?? ?? ?? 48 89 95 ?? ?? ?? ?? 48 8D 05 ?? ?? ?? ?? 48 89 01 48 8D 41 ?? 48 89 85 ?? ?? ?? ?? 48 8D 41 ?? 48 89 85 ?? ?? ?? ?? 0F 57 C0 0F 11 41 ?? 0F 11 41 ?? 48 89 8D ?? ?? ?? ?? 0F 11 41 ?? 48 8B 0D ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? BA ?? ?? ?? ?? FF 15",
      ]
      offset = 14
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = ["89 D7 48 89 CE 48 8D 05 ?? ?? ?? ?? 48 89 01 E8 ?? ?? ?? ?? B0 ?? 86 86", "89 D7 48 89 CE 48 8D 05 ?? ?? ?? ?? 48 89 01 E8 ?? ?? ?? ?? 90 B0 ?? 86 86"]
      offset = 5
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

entry "DBStorage.ctor" {
  kind     = "function"
  hooked   = true
  notes    = "DBStorage::DBStorage(DBStorageConfig config, Bedrock::NotNullNonOwnerPtr<LevelDbEnv> levelDbEnv). Detour shape `(this, config_ptr, env_ptr) -> this`: rcx = this, rdx = a pointer to the DBStorageConfig and r8 = a pointer to the NotNullNonOwnerPtr (both by-value arguments larger than 8 bytes, so MSVC passes a pointer to a caller copy). The prologue saves r8 and rdx (`mov [rbp+730h],r8; mov [rbp+830h],rdx`) and later reads [r8+8] (the control block of the pointer) and config fields through rdx; the three callers pass `lea rdx,[rbp+..]` and `lea r8,[rbp+..]` (two stack copies) and do not read rax after the call (an MSVC constructor returns this in rax). Recipe 0 is the only function that loads the string `DBStorage::DBStorage`. Recipe 1 is a direct call (`lea rdx,[rbp+..]; lea r8,[rbp+..]; mov rcx,rbx; mov [rbp+..],rbx; call; mov rcx,[rbp+..]; mov rax,[rcx]; mov rax,[rax+disp]; lea rdx,[rbp+..]`), read as a branch target. The recipes share no anchor. Every displacement, immediate and branch byte is a wildcard. Check function_start. Grade: two recipes only. Hooked: `signature` probes it. What changed in 6ad79ee4-17d51891a1119914 (26.60), repaired in Plan 6c Task 8: the compiler now puts a nop after many calls, so an old pattern that ran past a call stopped matching. Recipe 1 is now a pattern_any with the nop alternative (the call is read before the nop). Recipe 0 still matched. Class: would have survived with a pattern that ends at the call."

  recipe {
    step "string_xref" { text = "DBStorage::DBStorage" }
  }

  recipe {
    step "pattern_any" {
      patterns = ["48 8D 55 ?? 4C 8D 85 ?? ?? ?? ?? 48 89 D9 48 89 9D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B 8D ?? ?? ?? ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 55", "48 8D 55 ?? 4C 8D 85 ?? ?? ?? ?? 48 89 D9 48 89 9D ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8B 8D ?? ?? ?? ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8D 55"]
      offset = 21
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "DBStorage.checkShutdownDone" {
  kind     = "function"
  hooked   = true
  notes    = "bool DBStorage::checkShutdownDone(), DBStorage.vtable slot 19. Detour shape `(this) -> bool`: rcx = this and nothing else is read before it is set (the prologue is `push rsi; push rdi; push rbx; sub rsp,80h; test byte ptr [rcx+1BBh],1`); the result is the low byte of eax (`mov eax,edi` with dil 0 or 1). The first test reads +1BBh (mShutdownStarted by header order); mShutdownDone is +1BDh. Recipe 0 is the start of the body (`test byte ptr [rcx+disp],imm; je; mov rsi,rcx; mov rcx,[rcx+disp]; test rcx,rcx; je; mov rax,[rcx]; mov rax,[rax+disp]; call [guard]`), then function_start_of. Recipe 1 is the direct call in the DBStorage deleting destructor (DBStorage.vtable recipe 1), read as a branch target; that is its only direct caller. Checks: function_start, and in_vtable of DBStorage.vtable in slots 15 to 23 (the known slot 19, four either side). Hooked: `signature` probes it. What changed in 6ad79ee4-17d51891a1119914 (26.60), repaired in Plan 6c Task 8: the compiler now puts a nop after many calls, so an old pattern that ran past a call stopped matching. Recipe 1 (the DBStorage destructor call) is now a pattern_any with the nop alternative (the call is read before the nop). Recipe 0 is now a pattern_any that ends before the first virtual call: `test byte ptr [rcx+..],1; je` (26.51) or `movzx eax,byte ptr [rcx+..]; test al,1; je` (26.60), then `mov rsi,rcx; mov rcx,[rcx+..]; test rcx,rcx; je`, then function_start_of. Evidence on 26.60: the destructor call, drafted from the old destructor, goes to the candidate; the candidate tests the same byte (1BBh, mShutdownStarted) and the same member at +48h as the old body. Class: real code change (flag test encoding, virtual call through a sub-object). What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the slot is 24: it was 19 on 1.26.65.1 and 20 on 1.26.70.3, so the in_vtable window is now 15 to 27 (the three known slots with 4 slots below the lowest and 3 above the highest; slot 25 holds a short function that is not of this shape). The window moved because two pieces of evidence show the value is right: (1) a pattern drafted from the middle of the 1.26.70.3 body (`movzx ecx,byte [rsi+1D5h]; mov al,1; test cl,1; jne; movzx eax,byte [rsi+1D1h]; test al,1; jne; movzx eax,byte [rsi+1D2h]; test al,1; jne; mov al,1; xchg [rsi+1D4h],al; mov rcx,[rsi+..]`) matches once on 1.26.70.3, once on 1.26.65.1 and once on 1.27.0.20, inside the function that both recipes give; (2) the function two slots before the target (slot 18 on 1.26.70.3, 17 on 1.26.65.1, drafted from its body: `sub rsp,..; mov al,1; xchg [rcx+..],al; mov rcx,[rcx+..]; lea rax,[rip+..]`) matches once on each build and is slot 22 on 1.27.0.20, so the target at slot 24 follows the same function, leaf and function layout (the three adjacent functions have the same distances in the code). Recipe 0 has a third alternative: the compiler moves `mov rsi,rcx` before the flag test, so after `test al,1; je near` the code is `mov rcx,[rsi+..]; test rcx,rcx; je short` (`48 8B 4E ??` in place of `48 89 CE 48 8B 49 ??`). Recipe 1 is unchanged. Class: would have survived with a better recipe for recipe 0; four virtuals were added before the slot, which the window covers."

  recipe {
    step "pattern_any" {
      patterns = ["F6 81 ?? ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 89 CE 48 8B 49 ?? 48 85 C9 74", "0F B6 81 ?? ?? ?? ?? A8 ?? 0F 84 ?? ?? ?? ?? 48 89 CE 48 8B 49 ?? 48 85 C9 74", "0F B6 81 ?? ?? ?? ?? A8 ?? 0F 84 ?? ?? ?? ?? 48 8B 4E ?? 48 85 C9 74"]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern_any" {
      patterns = ["89 D7 48 89 CE 48 8D 05 ?? ?? ?? ?? 48 89 01 E8 ?? ?? ?? ?? B0 ?? 86 86", "89 D7 48 89 CE 48 8D 05 ?? ?? ?? ?? 48 89 01 E8 ?? ?? ?? ?? 90 B0 ?? 86 86"]
      offset = 15
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}

  check "in_vtable" {
    vtable   = "DBStorage.vtable"
    min_slot = 15
    max_slot = 27
  }
}

entry "DBStorage.mFullPath" {
  kind  = "field"
  notes = "Offset in DBStorage of mFullPath (Core::PathBuffer<std::string>, the world folder): 98h on 6aed1906-b127418e74d2f2f9 (26.63), B0h on 6afa4e47-dadc375797a3d31a (70.26). The fixed amml-game mirror DbStorageLayout (98h) is therefore wrong on 70.26: read this entry. Recipe 0 is in DBStorage.ctor: after the member before it is copied from the config (`mov rax,[cfg+68h]; mov [this+..],rax`) the constructor clears the string and moves the config path into it (`movups [this+..],xmm6` twice, `movups xmm0,[cfg+8]; movups xmm1,[cfg+18h]; movups [this+..],xmm1; movups [this+disp32],xmm0`); offset 40, the displacement of operand 0 of the last store (the start of the string). Recipe 1 is DBStorage::getFullPath, slot 9 of DBStorage.vtable on both builds, a leaf `lea rax,[rcx+disp32]; ret` that returns the member: vtable_slot 9, read_pointer, then the displacement of operand 1 of the lea. Recipe 1 alone would be refused (vtable-only rule); it counts only as agreement with recipe 0. The two recipes are in two functions. Every displacement, immediate and branch byte is a wildcard; the REX and ModRM bytes of recipe 0 too. Range window 60h..140h. Evidence on both builds: the constructor moves the DBStorageConfig path (config+8) into this member, and the getFullPath leaf returns its address (`lea rax,[rcx+98h]` on 26.63, `lea rax,[rcx+0B0h]` on 70.26, each found once in the image). Class: new entry; the member moved by 18h on 70.26. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): B0h, as before. DBStorage gained virtuals and getFullPath moved from slot 9 to slot 17, so the old recipe 1 (vtable_slot 9) read another function. Recipe 1 is now the string copy in a DBStorage virtual: the size at +10h, the capacity test at +18h, then `mov r14,[rdi+..]; jmp; lea r14,[rdi+..]`, the displacement of the mov. It is in another function than recipe 0. Class: would have survived with a better recipe."

  recipe {
    step "ref" { entry = "DBStorage.ctor" }
    step "pattern" {
      bytes  = "48 8B ?? ?? 48 89 ?? ?? ?? ?? ?? 0F 11 ?? ?? ?? ?? ?? 0F 11 ?? ?? ?? ?? ?? 0F 10 ?? ?? 0F 10 ?? ?? 0F 11 ?? ?? ?? ?? ?? 0F 11 ?? ?? ?? ?? ??"
      offset = 40
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "48 8B 0D ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? B2 ?? FF 15 ?? ?? ?? ?? 88 45 ?? 0F 57 C0 0F 29 45 ?? 0F 29 45 ?? 48 8B 9F ?? ?? ?? ?? 48 83 BF ?? ?? ?? ?? ?? 72 ?? 4C 8B B7 ?? ?? ?? ?? EB ?? 4C 8D B7 ?? ?? ?? ?? 48 85 DB 0F 88 ?? ?? ?? ?? 48 83 FB ??"
      offset = 53
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 96
    max = 320
  }
}
