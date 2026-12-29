entry "RenderChunkBuilder.build" {
  kind   = "function"
  hooked = true
  notes  = "void RenderChunkBuilder::build(..): the function that meshes one render chunk. rcx = this (the builder, [this+10h] is its BlockTessellator), rdx = the render chunk object, r8d = an integer the body never reads, r9d = an integer that the body stores at BlockTessellator+0ECh, [rsp+28h] at entry = a bool that the body stores at BlockTessellator+0F0h, [rsp+30h] = a pointer whose first qword the body stores at BlockTessellator+10h. It returns nothing. It calls BlockTessellator.setRegion and, per block, BlockTessellator.tessellateInWorld or BlockTessellator.tessellateOpaqueCube. It has one caller, a function that stamps the time and passes all its arguments on with the first two swapped. Recipe 0 is the head of the body (`mov esi,r9d; mov [rbp+..],rdx; mov r13,rcx; lea r12,[rcx+..]; cmp byte ptr [rcx+..],..; jne`), then function_start_of. Recipe 1 is the one call site: `mov [rsp+..],r13; mov [rsp+..],r12b; mov rcx,rsi; mov rdx,rdi; mov r8d,r14d; mov r9d,ebx; call`, read as a branch target. The two recipes are in two functions and share no bytes. Every displacement, immediate and branch byte is a wildcard. Check function_start, which recipe 1 can fail. Values: 0x77e0830 on 6b1c57c1-68a616ef3d913448 (1.26.71.1), 0x77bb600 on 6aff85c6-40f68c25bd19613b (1.26.70.3)."

  recipe {
    step "pattern" { bytes = "44 89 CE 48 89 95 ?? ?? ?? ?? 49 89 CD 4C 8D A1 ?? ?? ?? ?? 80 B9 ?? ?? ?? ?? ?? 0F 85" }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes  = "4C 89 6C 24 ?? 44 88 64 24 ?? 48 89 F1 48 89 FA 45 89 F0 41 89 D9 E8"
      offset = 22
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}
