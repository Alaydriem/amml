entry "BlockSerializationUtils.tryGetBlockFromNBT" {
  kind      = "function"
  msvc_name = "?tryGetBlockFromNBT@BlockSerializationUtils@@YA?AU?$pair@W4NBTState@BlockSerializationUtils@@PEBVBlock@@@std@@AEBVCompoundTag@@PEAUNbtToBlockCache@1@@Z"
  notes     = "std::pair<NBTState, Block const*> BlockSerializationUtils::tryGetBlockFromNBT(CompoundTag const&, NbtToBlockCache*): a free function, rcx = the 16-byte result (hidden return pointer; the Block* is at +8), rdx = the tag, r8 = the cache (may be null). It first looks up the 4-character name key in the tag (CompoundTag contains, then get). The structure palette parser calls it for each palette entry and reads the Block* at result+8. Recipe 0 is the body head (`mov rdi,r8; mov r14,rdx; mov rsi,rcx; lea r13,[rip+..]; mov [rbp+..],r13; mov qword ptr [rbp+..],4; lea rdx,[rbp+..]; mov rcx,r14`), then function_start_of. Recipe 1 is the palette parser call (`test rax,rax; je; lea rcx,[rbp+..]; mov rdx,rax; lea r8,[rbp+..]; call`). Check function_start. Recipe 0 now starts at `mov r14,rdx` and wildcards the register of the name key (r13 on 26.51, r15 on 26.60); it ends at the CompoundTag contains call. Recipe 1 is a pattern_any, one alternative per shape, the call at offset 19 in both: alternative 0 (26.51) from `test rax,rax`, with `lea r8,[rbp+disp8]`; alternative 1 (26.60) from the je, with `lea r8,[rbp+disp32]` and the nop and the result read after the call. What changed in 6ad79ee4-17d51891a1119914 (26.60): the name key is in r15 and the palette parser has its locals at disp32 frame offsets. The 26.60 function was accepted on two facts from the 26.51 function: the same body (the 4-character key, contains, then get and `lea rdx,[rax+8]`, the same texts name, states, version and minecraft), and the same caller shape (the structure palette parser passes a non-null cache in r8 right after a null test of the tag). Would have survived with a better recipe. What changed in 6aff85c6-40f68c25bd19613b: the body head is the same (the saved arguments, `lea reg,[rip+..]` of the name key, the key stored with the length 4, `lea rdx,[rbp+..]; mov rcx,<tag>; call` of CompoundTag contains), but the result is now saved after the cache (`mov rsi,r8; mov r13,rdx; mov rdi,rcx`), the key register is rbx, and the lea and the store have the REX.W prefix (48) instead of REX.WR (4C). Recipe 0 is now a pattern_any: alternative 1 is that head with the register bytes wildcarded; it keeps the length 4 as a literal (kept with literal_ok), because with the length wildcarded a second function with the same head (a key of length 0Bh) also matches. It matches once on 6aff85c6-40f68c25bd19613b and not on 6afa31ec-6f4b2f38c1f772e3. Class: would have survived with a better recipe (register allocation)."

  recipe {
    step "pattern_any" {
      patterns = [
        "49 89 D6 48 89 CE 4C 8D ?? ?? ?? ?? ?? 4C 89 ?? ?? 48 C7 45 ?? ?? ?? ?? ?? 48 8D 55 ?? 4C 89 F1 E8",
        "49 89 ?? 48 89 ?? 48 8D ?? ?? ?? ?? ?? 48 89 ?? ?? 48 C7 45 ?? 04 00 00 00 48 8D 55 ?? 4C 89 ?? E8",
      ]
      literal_ok = [
        "1.21: the key length 4 of the name key (mov qword ptr [rbp+..],4): another function with the same head stores the length 0Bh of a longer key",
        "1.22: the key length 4, second byte",
        "1.23: the key length 4, third byte",
        "1.24: the key length 4, fourth byte",
      ]
    }
    step "function_start_of" {}
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 85 C0 74 ?? 48 8D 8D ?? ?? ?? ?? 48 89 C2 4C 8D 45 ?? E8",
        "74 ?? 48 8D 8D ?? ?? ?? ?? 48 89 C2 4C 8D 85 ?? ?? ?? ?? E8 ?? ?? ?? ?? 90 48 8B 85 ?? ?? ?? ?? 48 85 C0",
      ]
      offset = 19
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}
