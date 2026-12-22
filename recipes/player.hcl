entry "Player.getPlayerGameType" {
  kind     = "function"
  notes    = "GameType Player::getPlayerGameType() const: rcx the player, the type in eax (Survival 0, Creative 1, Adventure 2, Default 5, Spectator 6; -1 when the component is missing). The body looks up the game type component through the entity context at this+8 (type hash 88D3EDDFh), and when the type is Default it tail-calls the level's default game type (`mov rcx,[rcx+1D8h]; mov rax,[rcx]; mov rax,[rax+460h]; ... jmp rdx`, Actor::mLevel and Level slot 140). Many callers hold the same code inline; Player::isCreative and the other tests next to it inline it too. Recipe 0 is the end of the body: `mov eax,[rdx+r9*4]; cmp eax,..; jne; mov rcx,[rcx+..]; mov rax,[rcx]; mov rax,[rax+..]; mov rdx,[guard]`, then function_start_of. Recipe 1 is the call in the game type condition test (a small function that compares the game type of a player with an argument and a negate flag): `sete al; jmp short; xor eax,eax; jmp short; mov rcx,reg; call`, read as the call target; the register bytes and the jump distances are wildcards. Until 1.26.65.1 recipe 1 was the call in the SetPlayerGameTypePacket handler (NetEventCallback slot 224): `cmp qword ptr [rbx+..],..; je; mov ebx,[rsi+..]; mov rcx,rdi; call`. The two recipes are in two functions. Every displacement, immediate and branch byte is a wildcard. The check is function_start. The ModRM bytes of the compare, the load and the mov in recipe 1 are wildcards. What changed in 6ad79ee4-17d51891a1119914 (26.60): the SetPlayerGameTypePacket handler holds the player in rbx and the new type in edi (rdi and ebx on 26.51); recipe 0 agrees. Would have survived with a better recipe. What changed in 6afa4e47-dadc375797a3d31a (preview 26.70.26): the entity component lookup no longer inlines the type hash probe loop (it calls a lookup function with the hash), so the body is a different shape; the end of the body is now `mov eax,[rdx+rcx*4]; cmp eax,5; jne rel32; mov rcx,[rsi+..]; test rcx,rcx; jne` (the Level pointer is checked, with an assert block before the level call). Recipe 0 is now a pattern_any with one alternative per shape. Recipe 1 gained a `test reg,reg; je` before the compare (the player pointer test) because the old pattern matched twice on 26.70.26 (the other match is a large function); the longer pattern still matches once on every build. The SetPlayerGameTypePacket handler keeps the same call order on 26.70.26 (get type, set type, a level call, get type again), so recipe 1 agrees with recipe 0. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the old handler pattern (the player pointer test, then the call) has no match; the SetPlayerGameTypePacket handler was not found again (the callers of this function on 1.26.70.3 are four sites, none with the old handler shape). Recipe 1 now anchors on the call in the game type condition test, which has the same code on 1.26.65.1 and 1.26.70.3 (`call; cmp eax,[rsi+8]; sete al; cmp [rsi+0Ch],al; jmp; xor eax,eax; cmp [rsi+0Ch],al; setne al`, the default game type id 5 in the branch before it); the old handler pattern is dropped because on 1.26.65.1 both patterns would match, at two places, and a pattern_any needs one place. The new pattern matches once on each build and gives the same function as recipe 0 on each. Evidence from 1.26.65.1: (1) the old call sites that read a player through a virtual and call this function (`call [vslot]; test rax,rax; je; mov rcx,rax; call; nop; jmp; mov eax,-1; mov [rbp+..],eax; lea rdx; lea rcx; lea r8; call`, two functions) are on 1.26.70.3 two functions with the same code that call the candidate (recipe 0 gives the same function); (2) the old condition test calls the old function at the same place in the same body as the candidate is called in the 1.26.70.3 test (an inline entity lookup for the game type hash 88D3EDDFh, a compare of the component value with 5, and the call). Would have survived with a better recipe.  What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the function exists out of line on every build (4 direct callers on 1.26.70.3, 35 on 1.27.0.20, the preview code shape). Recipe 0 has a third alternative: the end of the body with a short `jne` after the compare with 5 (`mov eax,[rdx+rcx*4]; cmp eax,5; jne short; mov rcx,[rsi+..]; test rcx,rcx; jne short`), the ModRM bytes of the level load wildcarded. Recipe 1 is now a pattern_any with two alternatives: alternative 1 is the condition test of 1.27.0.20, where the compare with the argument is done before the jump (`cmp reg,[rsi+8]; jmp short; xor eax,eax; jmp short; mov rcx,reg; call`) and the `sete al` comes after the call returns to the join; both end at the call and read the branch target at offset 12. Evidence from 1.26.70.3: (1) the two player-through-a-virtual call sites of that build (`call [vslot]; test rax,rax; je; mov rcx,rax; call; nop; jmp; mov eax,-1`) have twins on 1.27.0.20 whose call target is the function found by recipe 0; (2) the condition test of that build (the compare of the game type with 5 and the argument, then the call at the same place of the same body) has a twin of the same structure that calls the same function. Class: would have survived with a better recipe. The disp8 of the compare in alternative 1 of recipe 1 is a wildcard: the alternative still matches once on 1.27.0.20 and 0 times on 1.26.70.3 and 1.26.65.1."

  recipe {
    step "pattern_any" {
      patterns = [
        "42 8B 04 8A 83 F8 ?? 75 ?? 48 8B 89 ?? ?? ?? ?? 48 8B 01 48 8B 80 ?? ?? ?? ?? 48 8B 15",
        "8B 04 8A 83 F8 ?? 0F 85 ?? ?? ?? ?? 48 8B 8E ?? ?? ?? ?? 48 85 C9 75 ??",
        "8B 04 8A 83 F8 ?? 75 ?? 48 8B ?? ?? ?? ?? ?? 48 85 C9 75 ??",
      ]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "0F 94 C0 EB ?? 31 C0 EB ?? ?? 89 ?? E8",
        "3B ?? ?? EB ?? 31 C0 EB ?? ?? 89 ?? E8",
      ]
      offset = 12
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "Player.playerInventory" {
  kind     = "field"
  notes    = "Offset of std::unique_ptr<PlayerInventory> Player::mInventory: 5B8h on 26.51, the anchor of the inventory chain (Player, then PlayerInventory, then its Inventory). LeviLamina header sum: 5B8h. Both recipes are the inline Player::setSelectedItem: load the PlayerInventory (`mov rax,[rdi+5B8h]`), then its Inventory (`mov rcx,[rax+0B8h]`) and the selected slot (`mov edx,[rax+10h]`), then call FillingContainer::setItem (slot 12). The low bytes of those two PlayerInventory displacements are kept, so the anchor fails when the PlayerInventory mirror moves (mSelected 10h, mInventory 0B8h; the class has two 8-byte listener bases). Recipe 0 also tests the selected container id (`cmp byte ptr [rax+0B0h],0; jne`), whose low byte is kept too. Recipe 1 is a second function that calls setItem with the slot from a register. Both read the displacement of the first load. Range window 580h..600h."

  recipe {
    step "pattern" {
      bytes      = "48 8B 87 ?? ?? ?? ?? 80 B8 B0 ?? ?? ?? ?? 75 ?? 48 8B 88 B8 ?? ?? ?? 8B 50 10 48 8B 01 48 8B 40 ?? 49 89 F0 FF 15"
      literal_ok = [
        "9: cmp byte ptr [rax+0B0h]: PlayerInventory::mSelectedContainerId, part of the mirror this entry anchors",
        "19: mov rcx,[rax+0B8h]: PlayerInventory::mInventory, part of the mirror this entry anchors",
        "25: mov edx,[rax+10h]: PlayerInventory::mSelected, part of the mirror this entry anchors",
      ]
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes      = "48 8B 87 ?? ?? ?? ?? 48 8B 88 B8 ?? ?? ?? 48 8B 01 48 8B 40 ?? 89 DA 4D 89 F0 FF 15"
      literal_ok = ["10: mov rcx,[rax+0B8h]: PlayerInventory::mInventory, part of the mirror this entry anchors"]
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 1408
    max = 1536
  }
}

entry "Player.getPlayerPermissionLevel" {
  kind     = "function"
  notes    = "PlayerPermissionLevel Player::getPlayerPermissionLevel() const: rcx the player, the level in al (Visitor 0, Member 1, Operator 2, Custom 3). It is a plain function, not a virtual: on 26.63 it has three direct callers and no vtable holds it. Found from the isOperator wrapper (`mov rcx,[rcx+8]; call; cmp al,2; setge al`) and the server function that does `call; cmp al,2; jl`. The body looks up the AbilitiesComponent through the entity context at this+8 and returns byte +1 of it (LayeredAbilities::mPermissions: byte 0 the command permission \"permissionsLevel\", byte 1 the player permission \"playerPermissionsLevel\"; the LayeredAbilities load stores the two tags at [rsi] and [rsi+1]). When the player has no AbilitiesComponent the body calls a no-return error path, so call it only with the live local player of a loaded world. Recipe 0 is the end of the body: `imul rcx,rdx,<pool element size>; movzx eax,byte [rax+rcx+1]; add rsp,..; ret`, then function_start_of. The disp8 +1 is kept: Player::getCommandPermissionLevel has the same end with byte +0 (`movzx eax,byte [rax+rcx]`). The REX and ModRM bytes of the imul and the SIB byte of the movzx are wildcards; the movzx ModRM 44h is kept, because it fixes the form with a disp8, so that byte 11 is the +1 displacement (getCommandPermissionLevel uses ModRM 04h with no displacement). `add rsp` is the epilogue and stays. Recipe 1 is the call in the isOperator wrapper, read as the call target; the compare with 2 (Operator) is kept because it tells this call from other bool wrappers. The REX, ModRM and disp8 of the `mov rcx,[rcx+8]` and the ModRM of the setge are wildcards; `3C` is the al-only form of cmp and stays, because the call result is in al. The two recipes are in two functions and share no bytes. The check is function_start. Layout gate: 26.63 only (entry_is LevelChunk.mSubChunks = 456); on 70.x the function is inlined into its callers, which call the AbilitiesComponent getter and read byte +1 of the component (the isOperator wrapper is `mov rcx,[rcx+8]; lea rdx,[rsp+..]; call getter; mov rax,[rsp+..]; cmp byte ptr [rax+1],2; setge al`); the replacement is Player.getAbilitiesComponent (70.x) plus AbilitiesComponent.mPlayerPermissions (both builds). What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): this release has the 70.x memory layout (LevelChunk.mSubChunks = 228h) but keeps this function out of line with the 1.26.65.1 body (three callers; the server caller still does `call; cmp al,2`), and Player.getAbilitiesComponent does not exist in it. The layout gate (entry_is LevelChunk.mSubChunks = 456) is therefore removed; the entry means the same function on both gate builds, and the actor.permission `getter` shape uses it there. Both recipes are unchanged and agree on 1.26.70.3. Evidence from 1.26.65.1: (1) recipe 0, the body end drafted on the old build (the permission byte +1 of the abilities entry), matches once on 1.26.70.3; (2) recipe 1, the isOperator wrapper's call (`call; cmp al,2; setge`), drafted on the old build, matches once and its call target is the same function. Shape gate: entry_is core.codeShape = 0 (the release shape, 1.26.65.1 and 1.26.70.3); on the preview shape (1.26.70.26, 1.27.0.20) this function is not out of line and the entry is not for this build."

  recipe {
    step "pattern" {
      bytes      = "?? 69 ?? ?? ?? ?? ?? 0F B6 44 ?? 01 48 83 C4 ?? C3"
      literal_ok = ["11: movzx eax,byte [rax+rcx+1]: byte +1 is the player permission; getCommandPermissionLevel has the same end with byte +0 (26.62, 26.63)"]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes      = "?? 8B ?? ?? E8 ?? ?? ?? ?? 3C 02 0F 9D ?? 48 83 C4 ?? C3"
      offset     = 4
      literal_ok = ["10: cmp al,2: PlayerPermissionLevel::Operator, tells the isOperator wrapper from other bool wrappers (26.62, 26.63)"]
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}

  check "entry_is" {
    entry = "core.codeShape"
    value = 0
  }
}

entry "Player.getAbilitiesComponent" {
  kind     = "function"
  notes    = "gsl::not_null<AbilitiesComponent*>* getAbilitiesComponent(Player const* this, gsl::not_null<AbilitiesComponent*>* out) on 70.x: rcx = the player, rdx = an 8-byte out slot; the function writes the component pointer to *out and returns out in rax. A non-virtual function (an instantiation of the Actor component getter for AbilitiesComponent) with about 190 direct callers. The body reads the EnTT registry at [this+10h] and the entity id at [this+18h] (the entity context at this+8), calls the storage lookup with the AbilitiesComponent type hash 68B75D48h in edx, checks the entity in the sparse set, and stores `page + (index & 7Fh) * 5B8h` to *out. When the player has no AbilitiesComponent it asserts and calls a no-return error path, so call it only with the live local player of a loaded world. It replaces Player.getPlayerPermissionLevel (26.63), which is inlined on 70.x: the player permission level is the byte at AbilitiesComponent.mPlayerPermissions in the returned component. Recipe 0 is the head of the body: `mov rsi,rdx; mov rax,[rcx+10h]; mov ebx,[rcx+18h]; mov rcx,rax; mov edx,68B75D48h; call`, then function_start_of; the hash is kept, because 33 functions share this head with other component hashes; every REX, ModRM and displacement byte is a wildcard. Recipe 1 is the call in the isOperator wrapper (`mov rcx,[rcx+8]; lea rdx,[rsp+..]; call; mov rax,[rsp+..]; cmp byte ptr [rax+1],2; setge al`), read as the call target; the compare with 2 (Operator) is kept, the permission displacement and every register and displacement byte are wildcards. The two recipes are in two functions. The check is function_start (recipe 1 can fail it). Evidence from the 26.63 function: (1) its isOperator wrapper caller (`mov rcx,[rcx+8]; call getPlayerPermissionLevel; cmp al,2; setge al`) is found once on 70.26 with the inlined body, and it calls this function and compares byte +1 of the result with 2; (2) its server caller (`mov rsi,r8; mov rdi,rcx; add rcx,-10h; movzx r8d,byte ptr [r8+10h]; virtual call; test; je; cmp qword ptr [rdi+disp],0; je; call getPlayerPermissionLevel; cmp al,2; jl`) is found on 70.26 with the same head, and it calls this function and does `cmp byte ptr [rax+1],2; jl`; the 26.63 body used the same type hash 68B75D48h, the same entity masks (3FFFFh, shift 0Bh, 7FFh, FFFC0000h) and the same pool element size 5B8h. Gate: 70.x only (entry_is LevelChunk.mSubChunks = 552); on 26.63 no out-of-line getter for this component exists (every user inlines the lookup). What changed in 6afa4e47-dadc375797a3d31a: EnTT component lookups call a storage lookup with the hash instead of inlining it, and getPlayerPermissionLevel is inlined into its callers. Class: real code change. Shape gate: entry_is core.codeShape = 1 (the preview shape, 1.26.70.26 and 1.27.0.20); on the release shape (1.26.65.1, 1.26.70.3) this function is not out of line and the entry is not for this build. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the guard is core.generation = 1 now. It was LevelChunk.mSubChunks = 228h, and that offset is 208h there. Class: the guard was the fault, not the entry."

  recipe {
    step "pattern" {
      bytes      = "?? 89 D6 ?? 8B ?? ?? 8B ?? ?? ?? 89 ?? BA 48 5D B7 68 E8"
      literal_ok = [
        "14: AbilitiesComponent type hash 68B75D48h: 33 functions share this head with other component hashes (70.26)",
        "15: as 14",
        "16: as 14",
        "17: as 14",
      ]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes      = "?? 8B ?? ?? ?? 8D ?? 24 ?? E8 ?? ?? ?? ?? ?? 8B ?? 24 ?? 80 ?? ?? 02 0F 9D"
      offset     = 9
      literal_ok = ["22: cmp byte ptr [rax+1],2: PlayerPermissionLevel::Operator, tells the isOperator wrapper from other getter-and-compare wrappers (70.26)"]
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

entry "Player.isCreative" {
  kind     = "function"
  notes    = "bool isCreative(Player const* this): rcx = the player, the result in al. A non-virtual function with about 40 direct callers on 26.63 and about 175 on 70.26. The body looks up the player's game type component through the entity context at this+8 (type hash 88D3EDDFh; inlined as `and reg,88D3EDDFh` and a probe loop on 26.63, a call of the storage lookup with the hash in edx on 70.26) and returns true when the type is Creative (1), or when it is Default (5) and the level's default game type, from a virtual call on Actor::mLevel ([this+200h]), is Creative; false when the component is missing. It is the test that GameMode::getMaxPickRange made inline on 26.63 before it chose 12.0 (creative) or 6.7: on 70.26 GameMode.getMaxPickRange is inlined and its callers call this function and then load 12.0 or 6.7 (`call; test al,al; jne; movss xmm0,[6.7]; jmp; movss xmm0,[12.0]`). A mod that called getMaxPickRange(gameMode) calls this with the game mode's player (GameMode.mPlayer) and uses 12.0 when it returns true, else 6.7 (the two constants are the same on 26.63 and 70.26). Recipe 0 is the end of the body after the level virtual call: `mov ecx,eax; mov al,1; cmp reg,1; je; xor reg,5; xor ecx,1; or; sete al`, then function_start_of; the Creative id 1 of `cmp reg,1` is kept, because sibling game-type tests have the same tail with another id (one tests 6); the other immediates, the branch and every register byte are wildcards. Recipe 1 is a call site that is the same on every build: in a small function that opens with `push rsi; push rdi; sub rsp,..; mov rsi,rdx; mov rdi,rcx; call; test al,al; je; mov rcx,rdi; call`, the last call, read as the call target (`mov ecx,eax; mov al,1; test cl,cl; jne` follows it, outside the pattern); the frame size, the registers and the branch are wildcards. The two recipes are in two functions and share no bytes. The check is function_start (recipe 1 can fail it). No build gate: the function has the same meaning on 26.63 and 70.26. Evidence on 70.26, from the 26.63 GameMode::getMaxPickRange: (1) its three call sites in the item-use-on-actor transaction handler (the one function that loads `, maxPickRange = ` on both builds) are, on 70.26, calls of this function followed by the inline select of 12.0 or 6.7 and the same `ucomiss xmm6,xmm0; jbe` compare; the handler's fourth call (`call; test al,al; mov eax,7.0f; mov ecx,3.0f; cmovne`) calls the 26.63 out-of-line test on 26.63 and this function on 70.26; (2) the 26.63 getMaxPickRange body tests the game type with the same rule (type 1, or type 5 and the level default 1, through the level virtual at 460h, now 468h, the one-slot move that Actor.mLevel saw) and the 26.63 out-of-line test with this body is found by recipe 0 on 26.63. What changed in 6afa4e47-dadc375797a3d31a: the component lookup calls the storage lookup instead of inlining the hash probe; the tail is unchanged. Class: new entry (replacement for GameMode.getMaxPickRange). What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the function is at the same shape as on 70.26 and recipe 0 is unchanged. The call site that recipe 1 used until 1.26.65.1 (a function that opens `push rsi; push rdi; push rbp; push rbx; sub rsp,..; mov rsi,rdx; mov rdi,rcx; mov rcx,[rcx+..]; test rcx,rcx; je; call`) now has this function inlined (`call` of the entity lookup, then `cmp ebx,1`, `cmp ebx,5` and the level virtual), so it has no call to match. Recipe 1 is now the call in a small function that is on both builds with the same code (a player test, then this function). Evidence from 1.26.65.1: (1) that small function is found on 1.26.65.1 by the same pattern, once, and its last call goes to this function; (2) on 1.26.70.3 the same pattern matches once, its last call goes to the function that recipe 0 gives from the body tail, and the function that held the old call site (the twin pair of `cmp reg,24h; setae` functions) has the 1.26.70.3 body of this function in line. Class: would have survived with a better recipe."

  recipe {
    step "pattern" {
      bytes      = "89 C1 B0 ?? 83 ?? 01 74 ?? 83 ?? ?? 83 ?? ?? 09 ?? 0F 94 C0"
      literal_ok = ["6: cmp reg,1: GameType::Creative; sibling game-type tests have the same tail with another id (26.63, 70.26)"]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes  = "56 57 48 83 EC ?? ?? 89 ?? ?? 89 ?? E8 ?? ?? ?? ?? 84 C0 74 ?? ?? 89 ?? E8"
      offset = 24
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}

entry "Player.mGameMode" {
  kind  = "field"
  notes = "Offset of std::unique_ptr<GameMode> Player::mGameMode: AC8h on 26.63 (6aed1906-b127418e74d2f2f9), AE0h on 70.26 (6afa4e47-dadc375797a3d31a); AA0h on 26.51 and AC8h on 26.60 (the GameMode.getMaxPickRange notes). Recipe 0 is the item-use-on-actor transaction handler (the one function that loads the text `, maxPickRange = ` on both builds): after the distance call it keeps the distance and loads the player's game mode. It is a pattern_any, one alternative per shape: alternative 0 (26.63) `movaps xmm6,xmm0; mov rcx,[rdi+0AC8h]; call` (GameMode.getMaxPickRange); alternative 1 (70.26, getMaxPickRange inlined) `movaps xmm6,xmm0; mov rax,[rdi+0AE0h]; mov rcx,[rax+8]; call` (GameMode.mPlayer, then Player.isCreative, then the constants 12.0 and 6.7). It reads the displacement of the game mode load. Recipe 1 is a Player member function (0x1034b10 on 26.63, 0x2b6ac80 on 70.26) that, when a byte state of the player is 1, calls slot 8 of the game mode (stopBuildBlock in the header order): `movzx eax,byte ptr [rsi+..]; test eax,eax; je; cmp eax,1; jne; mov rcx,[rsi+..]; mov rax,[rcx]; mov rax,[rax+40h]; call [guard]`, ended at the call; it reads the displacement of the game mode load. The two recipes are in two functions and share no pattern bytes. Every displacement, immediate and branch byte is a wildcard; the ModRM bytes of the loads in recipe 0 are wildcards. Range window 900h..C00h. Not derived on builds before 26.63. No build gate: the member moves by 18h between the two builds and each build derives its own value."

  recipe {
    step "string_xref" { text = ", maxPickRange = " }
    step "pattern_any" {
      patterns = [
        "0F 28 F0 48 8B ?? ?? ?? ?? ?? E8",
        "0F 28 F0 48 8B ?? ?? ?? ?? ?? 48 8B 48 ?? E8",
      ]
      offset = 3
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "0F B6 86 ?? ?? ?? ?? 85 C0 74 ?? 83 F8 ?? 75 ?? 48 8B 8E ?? ?? ?? ?? 48 8B 01 48 8B 40 ?? FF 15"
      offset = 16
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 2304
    max = 3072
  }
}
