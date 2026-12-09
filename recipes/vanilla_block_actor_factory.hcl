entry "VanillaBlockActorFactory.createBlockActor" {
  kind  = "function"
  notes = "std::shared_ptr<BlockActor> VanillaBlockActorFactory::createBlockActor(BlockPos const&, BlockType const&), a namespace function: rcx = the hidden return pointer (16 bytes: element, control block), rdx = the position, r8 = the BlockType; it returns rcx in rax. The body calls BlockType::getBlockEntityType (0x35ae6c0 on 26.63) on r8, subtracts 1 and switches over 62 BlockActorType values (`cmp eax,3Dh; ja; jump table`); each case calls a make_shared helper with (&local, pos) and moves the result to [rcx]. Type 0 or an unknown type gives an empty pointer. How it was found: BlockActor::loadStatic (0x3301fb0) calls a global std::function<shared_ptr<BlockActor>(BlockPos const&, BlockType const&)> (impl pointer at 0x1296cf98); the function that fills that global (0x7012270) builds a std::function from a function pointer (`lea rax,[impl vtable]; mov [rbp-8],rax; lea rcx,[rip+..]; mov [rbp],rcx`), and the pointer is this function. The exe also holds the RTTI name of that function pointer type (`.P6A?AV?$shared_ptr@VBlockActor@@@std@@AEBVBlockPos@@AEBVBlockType@@@Z`). The function has no direct callers on 26.63. Recipe 0 is the switch head after the call of getBlockEntityType (`movzx eax,al; dec eax; cmp eax,imm8; ja rel32; lea rcx,[rip+..]; movsxd rax,[rcx+rax*4]; add rax,rcx; jmp rax`, then the first case up to its call), then function_start_of. Recipe 1 is the std::function build in 0x7012270, offset 11, the RIP target of `lea rcx,[rip+..]`. The two recipes are in two functions. Every displacement, immediate and branch byte is a wildcard. Value 0x7150f90 on 26.63 (6aed1906-b127418e74d2f2f9). What changed in 6afa4e47-dadc375797a3d31a: the function gained an argument and its body changed. It is now `createBlockActor(out, BlockPos const&, bool, BlockType const&)` (the position in rdx, a bool in r8b, the BlockType in r9: the BlockType moved from r8 to r9, a real code change that the loader and mod code must know about before they call it). It no longer calls BlockType::getBlockEntityType: it reads the block entity type byte straight from the BlockType (`movzx eax,byte ptr [rbx+disp]`), and first tries two other factories on the BlockType (two calls on `[BlockType+30h]`, then a helper that makes the actor); the 62-way switch (`dec eax; cmp eax,3Dh; ja; jump table`) and its first case are unchanged. Recipe 0 has a second alternative for the switch head with that load. In recipe 1 the std::function that holds the factory is built differently (the vtable pointer is stored at [rbp-10h] and the function pointer at [rbp-8]; `lea rax,[rip+..]; mov [rbp-..],rax; lea rax,[rip+..]; mov [rbp-..],rax; mov [rbp+..],r15; mov rcx,r15; call; nop; mov rax,[r14]; test rax,rax; je`), so alternative 1 reads the RIP target of the second `lea rax` in the function that fills the global std::function. Class: real code change (argument added); the recipes would have survived with a better recipe for the shape. Evidence on 6afa4e47-dadc375797a3d31a: (1) the function that holds the second alternative of recipe 1 is the only function on the new build that loads the address of the function that recipe 0 finds (one RIP-relative reference on each build, from the function that fills the std::function); (2) the 62-way switch with the same first case (`lea rbx,[rbp-20h]; mov rcx,rbx; mov rdx,rdi; call`) is in the same function that recipe 1 names. Layout gate: 26.6x form only (entry_is VanillaBlockActorFactory.createBlockActorForm = 0). On 1.26.70.3 (6aff85c6-40f68c25bd19613b), as on 70.26, (6afa4e47-dadc375797a3d31a) the function takes a byte in r8 and the BlockType in r9: that form is VanillaBlockActorFactory.createBlockActorWithFlag, and this name refuses as not for this build."

  recipe {
    step "pattern_any" {
      patterns = [
        "0F B6 C0 FF C8 83 F8 ?? 0F 87 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? 48 63 04 81 48 01 C8 FF E0 48 8D 5D ?? 48 89 D9 48 89 FA E8",
        "0F B6 83 ?? ?? ?? ?? FF C8 83 F8 ?? 0F 87 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? 48 63 04 81 48 01 C8 FF E0 48 8D 5D ?? 48 89 D9 48 89 FA E8",
      ]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 48 8D 0D ?? ?? ?? ?? 48 89 4D ?? 4C 89 7D ?? 48 8B 0D",
        "48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 4C 89 7D ?? 4C 89 F9 E8 ?? ?? ?? ?? 90 49 8B 06 48 85 C0 0F 84",
      ]
      offset = 11
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "function_start" {}

  check "entry_is" {
    entry = "VanillaBlockActorFactory.createBlockActorForm"
    value = 0
  }
}

entry "VanillaBlockActorFactory.createBlockActorForm" {
  kind  = "field"
  notes = "Helper: which argument list VanillaBlockActorFactory has on this build. 0: createBlockActor(rcx 16-byte hidden return, rdx BlockPos const&, r8 BlockType const&), the 26.6x form (6afa31ec-6f4b2f38c1f772e3). 1: createBlockActorWithFlag(rcx hidden return, rdx BlockPos const&, r8b flag, r9 BlockType const&), the 26.70 form (6aff85c6-40f68c25bd19613b). Recipe 0 reads the factory call in BlockActor.loadStatic, the std::function _Do_call through the global factory (`mov rax,[rcx]; mov rax,[rax+10h]`): alternative 0 (26.6x) `mov rdx,rbp; mov r9,r14; call [guard]` (out in rdx, the position in r8 as received, the BlockType in r9); alternative 1 (26.70) `mov [rbp+..],r14; mov [rsp+20h],r14; lea rdx,[rbp+..]; lea r12,[rbp+..]; mov r8,rbx; mov r9,r12; call [guard]` (out in rdx, the position in r8, a pointer to the flag byte in r9, the BlockType on the stack); register and displacement bytes are wildcards. Recipe 1 reads the head of the factory body up to its first call (the block entity type lookup): alternative 0 (26.6x) `push rbp; push r14; push rsi; push rdi; push rbx; sub rsp,..; lea rbp,[rsp+..]; mov qword ptr [rbp+..],imm; mov rbx,r8; mov rdi,rdx; mov rsi,rcx; mov rcx,r8; call` (the BlockType in r8); alternative 1 (26.70) the same head with `mov rbx,r9; mov rdi,rdx; mov rsi,rcx; mov [rbp+..],r8b; mov rcx,r9; call` (the flag byte in r8b is spilled, the BlockType is in r9). The switch after that call is the same on both forms, so it cannot tell them apart. Both recipes give the index of the alternative that matched (the `alternative` step). Each alternative matches once on its own build and 0 times on the other; the two recipes are in two functions. Every displacement, immediate and branch byte is a wildcard. Range window 0..1. A new form gets a new value and a new entry name. What changed in 6aff85c6-40f68c25bd19613b: the factory takes the flag form (as on the 26.70 preview) but its body keeps the 26.6x switch head, so the old recipe 1 read 0 on this build, a wrong value (a 26.6x-form call passes the BlockType where the flag goes). The preview alternatives were replaced by the release shapes. Evidence: (1) the factory body (createBlockActor recipe 0 and 1 agree on it) spills r8b and passes r9 to the type lookup; (2) its caller BlockActor.loadStatic passes the BlockType on the stack and a flag pointer in r9, and gets the flag from ILevel slot 13Dh (Level.isClientSide). What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the form is still 1 (the flag form), no new form. Recipe 0 alternative 1 is now the spill of the flag byte followed by the factory std::function load in BlockActor.loadStatic (`mov [rbp+..],al; mov rax,[rcx]; mov rax,[rax+..]`), with the displacements wildcarded; it no longer reads the argument registers, because the call setup changed order (the BlockType is stored to [rsp+20h] from rsi, the out pointer is `mov rdx,rbp`, the flag pointer `lea r9,[rbp+..]`) and the two orders have different lengths, so they cannot share one fixed-length pattern; form 0 has no such spill, so only alternative 0 matches on 26.6x, and only alternative 1 on the flag builds. Recipe 1 alternative 1 now ends at the spill of r8b (`mov rbx,r9; mov rdi,rdx; mov rsi,rcx; mov [rbp+..],r8b`), before the first call, because the body now first reads the component lookups on BlockType+30h (`lea r14,[r9+30h]; mov rcx,r14; call`) instead of calling the block entity type lookup at once; alternative 0 still ends at its call. Evidence from 1.26.70.3: (1) the factory head of that build matches the shortened pattern once, and the 1.27.0.20 match is the function that VanillaBlockActorFactory.createBlockActorWithFlag recipe 0 (the switch head, another anchor) resolves; (2) BlockActor.loadStatic of both builds calls ILevel slot 13Dh, spills the byte to the frame and passes a pointer to it in r9 with the BlockType on the stack. Class: would have survived with a better recipe."

  recipe {
    step "ref" { entry = "BlockActor.loadStatic" }
    step "pattern_any" {
      patterns = [
        "48 8B 01 48 8B 40 ?? 48 89 EA 4D 89 F1 FF 15",
        "88 45 ?? 48 8B 01 48 8B 40 ??",
      ]
    }
    step "alternative" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "55 41 56 56 57 53 48 83 EC ?? 48 8D 6C 24 ?? 48 C7 45 ?? ?? ?? ?? ?? 4C 89 C3 48 89 D7 48 89 CE 4C 89 C1 E8",
        "55 41 56 56 57 53 48 83 EC ?? 48 8D 6C 24 ?? 48 C7 45 ?? ?? ?? ?? ?? 4C 89 CB 48 89 D7 48 89 CE 44 88 45 ??",
      ]
    }
    step "alternative" {}
  }

  check "range" {
    min = 0
    max = 1
  }
}

entry "VanillaBlockActorFactory.createBlockActorWithFlag" {
  kind  = "function"
  notes = "std::shared_ptr<BlockActor> VanillaBlockActorFactory::createBlockActor(BlockPos const&, bool, BlockType const&), the 70.26 form (6afa4e47-dadc375797a3d31a): rcx = the 16-byte hidden return (element, control block), rdx = the position, r8b = a flag byte, r9 = the BlockType; it returns rcx in rax. The body first asks two component lookups on BlockType+30h (data-driven block entities) and, when one is present, calls a helper with (out, BlockType, pos, &flag); else it switches over the block entity type byte of the BlockType (BlockType+171h, minus 1, 62 cases) as the 26.63 form does. The flag: BlockActor.loadStatic gets it from ILevel vslot 13Dh (`mov rax,[r9]; call [rax+9E8h]`), whose body in the Level, ServerLevel and client Level vtables is `movzx eax,byte ptr [rcx+238h]; ret`; the Level constructor copies that byte from its argument block (`movzx eax,byte ptr [rsi+141h]; mov [rcx+238h],al` at 0x2fa3601); the header name of the member there is the client-side flag (not proven by a text). A caller passes what ILevel vslot 13Dh returns for its level, as loadStatic does. Recipe 0 is the switch head (`movzx eax,byte ptr [rbx+..]; dec eax; cmp eax,..; ja; lea rcx,[rip+..]; movsxd rax,[rcx+rax*4]; add rax,rcx; jmp rax`, then the first case up to its call), then function_start_of. Recipe 1 is the std::function build that stores this function pointer (`lea rax,[rip+impl vtable]; mov [rbp+..],rax; lea rax,[rip+..]; mov [rbp+..],rax; ...`), offset 11, the RIP target. The two recipes are in two functions; they use the same anchors as VanillaBlockActorFactory.createBlockActor (recipe 0: the 26.6x switch head, which the 26.70 release body keeps, or the preview head that reads the type byte; recipe 1: either std::function build). On 6aff85c6-40f68c25bd19613b (1.26.70.3) the body is `mov rbx,r9; ...; mov [rbp+..],r8b; mov rcx,r9; call <type lookup>; movzx eax,al; dec eax; ...`. Every displacement, immediate and branch byte is a wildcard. Check function_start. Layout gate: entry_is VanillaBlockActorFactory.createBlockActorForm = 1 (70.26); on 26.63 the old form is VanillaBlockActorFactory.createBlockActor and this name refuses as not for this build. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): recipe 1 alternative 1 (the std::function build that stores this function pointer) now ends at `test rax,rax` after `mov rax,[r14]`, because the branch after it is `je short` on this build and was `je rel32` on the preview; the two `lea rax,[rip+..]` stores, `mov [rbp+..],r15; mov rcx,r15; call; nop` are unchanged, with the displacements and RIP offsets wildcarded. Alternative 0 is unchanged. The longer pattern is needed: the shorter one that ends at the call matches a second function. Evidence from 1.26.70.3: (1) the function that builds the std::function on that build (the one place that loads this factory) has the same two stores and the same `mov [rbp+0x28],r15` before its call; the 1.27.0.20 build has exactly one place that loads the function found by recipe 0, with the same stores; (2) on both builds that function stores the new std::function into the global that BlockActor.loadStatic calls (inline on 1.26.70.3, through a helper on 1.27.0.20). Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "0F B6 C0 FF C8 83 F8 ?? 0F 87 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? 48 63 04 81 48 01 C8 FF E0 48 8D 5D ?? 48 89 D9 48 89 FA E8",
        "0F B6 83 ?? ?? ?? ?? FF C8 83 F8 ?? 0F 87 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? 48 63 04 81 48 01 C8 FF E0 48 8D 5D ?? 48 89 D9 48 89 FA E8",
      ]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 48 8D 0D ?? ?? ?? ?? 48 89 4D ?? 4C 89 7D ?? 48 8B 0D",
        "48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 48 8D 05 ?? ?? ?? ?? 48 89 45 ?? 4C 89 7D ?? 4C 89 F9 E8 ?? ?? ?? ?? 90 49 8B 06 48 85 C0",
      ]
      offset = 11
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "function_start" {}

  check "entry_is" {
    entry = "VanillaBlockActorFactory.createBlockActorForm"
    value = 1
  }
}
