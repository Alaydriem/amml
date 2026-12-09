entry "NameTagRenderObject.size" {
  kind     = "field"
  notes    = "sizeof(NameTagRenderObject): 0x90 (144) in 26.51 (header sum: string 32, two material pointers 16, two colours 32, vec3 12, scale 4, variant 24, optional<Quaternion> 20, line height 4, aligned to 8). The value is the stride of the vector of tags, and the size check of the NameTagRenderObject mirror of the mod. Recipe 0 is the render loop over a view object name tags (vtable slot 11 of LevelRendererPlayer): `add r15,90h; cmp r15,r12; jne`, read as the immediate of the add. Recipe 1 is the element move loop of the vector insert function (0x4703c70): `add r8,90h; add rcx,90h; je`, read as the immediate of the first add. They are in two functions. Every register, displacement and branch byte is a wildcard; the immediate is the value itself. What changed in 6ad79ee4-17d51891a1119914 (26.60): the value is still 0x90. The element copy loop of the vector insert function uses other registers and ends with `cmp rdi,r12; jne` (`call element-copy; mov rcx,[rbp-28h]; add rcx,90h; add rdi,90h; cmp rdi,r12; jne`), so recipe 1 is a pattern_any with one alternative per build. Class: would have survived with a better recipe. Cold run result: degraded (recipe 1 no match, recipe 0 agreed). What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): recipe 1 is now a single pattern on the element move of the vector insert function that extractNameTags calls five times: `movss xmm1,[r8+rdx]; movss [r8+8Ch],xmm1; add r8,imm; add rax,imm; je`, read as the immediate of the add (offset 15); registers, displacements and branch bytes are wildcards, the immediate is the value. The old recipe 1 (alternative `add rcx,imm; add rdi,imm; cmp rdi,r12; jne`, and the 26.51 alternative `add r8,imm; add rcx,imm; je`) gave 0x110 on 1.27.0.20 because that loop shape also matches an unrelated function with another element size of 110h, and the real insert function now uses other registers in its copy loop (`add rcx,imm; add r15,imm; cmp r15,rsi; jne`), so the old pattern landed on the wrong function; the loop shape is not used any more and the 26.51 alternative matched no gate build. Recipe 0 is unchanged and right. Evidence: (1) slot 11 of LevelRendererPlayer.vtable has the same render loop body on the old and new build, stride 90h; (2) the insert function that extractNameTags (slot 12) calls five times has the movss chain of recipe 1 and the stride 90h on each build, and the movss displacement 8Ch is 90h minus 4. Class: would have survived with a better recipe."

  recipe {
    step "pattern" {
      bytes  = "49 81 C7 ?? ?? ?? ?? 4D 39 E7 75 ?? 48 83 C4 ?? 5B 5F 5E 41 5C 41 5E 41 5F C3"
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "F3 ?? 0F 10 ?? ?? F3 ?? 0F 11 ?? ?? ?? ?? ?? ?? 81 ?? ?? ?? ?? ?? 48 05 ?? ?? ?? ?? 0F 84 ?? ?? ?? ??"
      offset = 15
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  check "range" {
    min = 64
    max = 256
  }

}
