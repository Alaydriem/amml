entry "CameraPreset.size" {
  kind     = "field"
  notes    = "sizeof(SharedTypes::v1_26_50::CameraPreset), the stride of CameraPresets::mPresets: 130h in 26.51. One recipe: the camera code that handles a CameraInstructionPacket (0x5679ad0) indexes the preset list with the preset index (`imul rax,rax,130h; add rbx,rax; mov rcx,rbx; call`) and reads the immediate. The count before it divides by 10h and multiplies by the inverse of 13h, the same size. Grade: the LeviLamina header sum (v1_21_90::CameraPreset with the v1_26_50 members). Every displacement and immediate is a wildcard. What changed in 6afa4e47-dadc375797a3d31a (preview 1.26.70.26): the size is still 130h. The preset name compare is inlined after the index (`lea rbx,[rax+rdx]; mov rcx,[rax+rdx+10h]; cmp qword ptr [rax+rdx+18h],10h; mov r8,rbx`), so the imul no longer ends in `add rbx,rax; mov rcx,rbx; call`: recipe 0 is a pattern_any with that shape as alternative 1 (the immediate is read from the imul in both). The function (found by its fingerprint) is the same camera handler: the element count is computed with the multiplicative inverse of 13h (stride 130h divided by 10h) as on the old build. Evidence on 6afa4e47: the imul stride in the index code (the old recipe), and the element count computed with the inverse of 13h in the same function. Class: would have survived with a better recipe (the compiler inlined the name compare). What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the function did not change; alternative 0 of recipe 0 (`imul rax,imm; add rbx,rax; mov rcx,rbx; call`) now also matches another function that indexes a list with stride B8h, so both alternatives of recipe 0 now start with the flag test before the index (`cmp byte ptr [rbp+..],1; jne near`, with the flag displacement and the jump offset wildcarded) and `offset = 10` puts the cursor on the imul. Alternative 0 is the 1.26.65.1 shape, alternative 1 the 1.26.70.x and later shape. Each alternative matches once on its own builds. Evidence: (1) the old camera handler has the flag test, then the imul by 130h, and the prefixed pattern matches once on each of the three builds in the function with that body; (2) the element count with the inverse of 13h (`mov reg,0x86bca1af286bca1b; imul`) sits in the same function on every build and not in the stride B8h function. Class: would have survived with a better recipe. The immediate of the cmp byte ptr [rbp+..],imm8 prefix is a wildcard in both alternatives: with it wildcarded each alternative still matches once on its own builds (alternative 0 on 1.26.65.1, alternative 1 on 1.26.70.3 and 1.27.0.20) and 0 times on the others, at the same place."

  recipe {
    step "pattern_any" {
      offset = 10
      patterns = [
        "80 7D ?? ?? 0F 85 ?? ?? ?? ?? 48 69 C0 ?? ?? ?? ?? 48 01 C3 48 89 D9 E8",
        "80 7D ?? ?? 0F 85 ?? ?? ?? ?? 48 69 ?? ?? ?? ?? ?? 48 8D ?? ?? 48 8B ?? ?? ?? 48 83 7C ?? ?? ?? 49 89 ??",
      ]
    }
    step "operand" {
      index = 2
      kind  = "immediate"
    }
  }

  check "range" {
    min = 256
    max = 512
  }
}
