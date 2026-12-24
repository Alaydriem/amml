entry "MinecraftUIRenderContext.vtable" {
  kind     = "global"
  notes    = "The vtable of MinecraftUIRenderContext (no RTTI, 41 slots), a helper for the slot entries of its virtuals. The constructor stores it first (`lea rax,[rip+..]; mov [rcx],rax`), then the client instance at +8, the ScreenContext at +10h, the MinecraftUIMeasureStrategy (its own vtable) at +18h, the text alpha 1.0 at +38h, the text item vector at +80h and the image item vector at +98h. UIScene::render builds one on its stack, hands it to ScreenView::render and flushes it; it has two callers. Recipe 0 is the head of the constructor: `mov rsi,rcx; lea rax,[rip+..]; mov [rcx],rax; mov [rcx+8],rdx; mov [rcx+10h],r8; mov rax,[rdx]; mov rax,[rax+..]; lea rdx,[rbp+..]; mov rcx,rbx; call [guard]`, read as the RIP target of the lea. Recipe 1 reaches the constructor from its caller: the prologue of UIScene::render (found by its own prologue and a thread-local guard test), then `mov r8,rdi; mov r9,rbx; call <ctor>` read as the call target, then the store of the vtable in that function. The two recipes are in three functions and the call path shares no pattern bytes with recipe 0. Every displacement, immediate and branch byte is a wildcard. The check is section .rdata. No build gate: builds before 26.63 are not supported (lead ruling; the gate LevelChunk.mSubChunks = 456 was removed because LevelChunk.mSubChunks is 228h on 1.26.70.26). Value F2D18C0h on 6ad79ee4-17d51891a1119914 (26.60). What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): the constructor has the same body (stores at +0, +8, +10h, the measure strategy vtable at +18h, 1.0f at +38h) but the compiler keeps the object and the client in other registers (rbx and rdi), so the ModRM bytes of `mov rsi,rcx` and `mov rcx,rbx` in recipe 0 are now wildcards; UIScene::render got one more push (r14), so recipe 1 starts at `sub rsp` and no longer includes the push list. Evidence: (1) the constructor body drafted from the old function matches once on the Preview, in a function with the same two callers (the second caller is the one that builds the context on its stack); (2) the old caller UIScene::render (thread-local guard test, then `mov r8,rdi; mov r9,rbx; call <ctor>`) is found again by the same anchor and calls the same function at the same place. Class: would have survived with a better recipe."

  recipe {
    step "pattern" {
      bytes  = "48 89 ?? 48 8D 05 ?? ?? ?? ?? 48 89 01 48 89 51 ?? 4C 89 41 ?? 48 8B 02 48 8B 80 ?? ?? ?? ?? 48 8D 55 ?? 48 89 ?? FF 15"
      offset = 3
    }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  recipe {
    step "pattern" { bytes = "48 81 EC ?? ?? ?? ?? 48 8D AC 24 ?? ?? ?? ?? 48 C7 85 ?? ?? ?? ?? ?? ?? ?? ?? 48 89 D7 48 89 CB 8B 05 ?? ?? ?? ?? 8B 0D ?? ?? ?? ?? 65 48 8B 14 25 ?? ?? ?? ?? 48 8B 0C CA 3B 81 ?? ?? ?? ?? 0F 8F ??" }
    step "pattern" {
      bytes  = "49 89 F8 49 89 D9 E8 ?? ?? ?? ??"
      offset = 6
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
    step "pattern" { bytes = "48 8D 05 ?? ?? ?? ?? 48 89 01 48 89 51 ?? 4C 89 41 ??" }
    step "operand" {
      index = 1
      kind  = "rip_target"
    }
  }

  check "section" {
    name = ".rdata"
  }

}

entry "MinecraftUIRenderContext.mScreenContext" {
  kind     = "field"
  notes    = "Offset in MinecraftUIRenderContext of mScreenContext, the ScreenContext* the context draws into: 10h on 26.60 (the client instance pointer is at +8). The slot 13 virtual loads it and reads the tessellator from it (the existing ScreenContext.tessellator entry, +0B0h on 26.60), which is how the value was confirmed. Recipe 0 is the constructor head: `lea rax,[rip+..]; mov [rcx],rax; mov [rcx+8],rdx; mov [rcx+..],r8; mov rax,[rdx]`, read as the displacement of the store of r8. Recipe 1 is the start of flushText (a different function): `mov [rbp+..],rcx; mov rax,[rcx+..]; xorps xmm0,xmm0; movaps [rbp+..],xmm0; mov rcx,[rax+..]; test rcx,rcx; je; lock inc dword ptr [rcx+8]`, read as the displacement of the load of rax, which reads the ScreenContext to get the font repository weak pointer. The recipes are in two functions and share no pattern bytes. Every displacement, immediate and branch byte is a wildcard. The check is a window around the known value. No build gate: builds before 26.63 are not supported (lead ruling; the gate LevelChunk.mSubChunks = 456 was removed because LevelChunk.mSubChunks is 228h on 1.26.70.26). Value 10h on 6ad79ee4-17d51891a1119914 (26.60). What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): flushText keeps its rcx in r13 instead of saving it to the frame, so the leading `mov [rbp+..],rcx` of recipe 1 is gone from the pattern; the pattern now starts at the load of the ScreenContext and runs through the next member loads (`mov rcx,[rax+..]; test; je; lock inc; mov rcx,[rax+..]; jmp; xor ecx,ecx; mov rdx,[rax+..]; mov [rbp+..],rdx; mov [rbp+..],rcx; mov rax,[rax+..]`) so that it stays unique, and it is read at offset 0 (the load of rax). Evidence: (1) the old flushText body (MinecraftUIRenderContext.flushText) reads the ScreenContext at +10h first thing, and the slot 7 function of the Preview has the same read followed by the same weak-pointer copy; (2) the constructor stores r8 at +10h on both builds (recipe 0). Class: would have survived with a better recipe."

  recipe {
    step "pattern" {
      bytes  = "48 8D 05 ?? ?? ?? ?? 48 89 01 48 89 51 ?? 4C 89 41 ?? 48 8B 02"
      offset = 14
    }
    step "operand" {
      index = 0
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" { bytes = "48 8B 41 ?? 0F 57 C0 0F 29 85 ?? ?? ?? ?? 48 8B 88 ?? ?? ?? ?? 48 85 C9 74 ?? F0 FF 41 ?? 48 8B 88 ?? ?? ?? ?? EB ?? 31 C9 48 8B 90 ?? ?? ?? ?? 48 89 95 ?? ?? ?? ?? 48 89 8D ?? ?? ?? ?? 48 8B 80 ?? ?? ?? ??" }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 8
    max = 64
  }

}

entry "MinecraftUIRenderContext.fillRectangle" {
  kind     = "vslot"
  notes    = "Slot of void MinecraftUIRenderContext::fillRectangle(RectangleArea const& area, mce::Color const& color, float alpha) in the MinecraftUIRenderContext vtable: 16 on 26.60. rcx the context, rdx the RectangleArea (four f32: x0, x1, y0, y1), r8 the Color (four f32, r g b a; only r, g and b are used), xmm3 the alpha. It draws at once with the game's ui_fill_color material (a call to 24E5500h with x0, y0, x1, y1 and the color), so nothing is queued and no flush is needed. Recipe 0 is the prologue (`push r14; push rsi; push rdi; push rbx; sub rsp,..; movaps [rsp+..],xmm6; movaps xmm6,xmm3; mov rbx,r8; mov rdi,rdx; mov rsi,rcx; mov rax,[rip+..]; xor rax,rsp; mov [rsp+..],rax; mov rcx,[rip+..]; test rcx,rcx; jne; mov rcx,[rip+..]`), then function_start_of and slot_of MinecraftUIRenderContext.vtable. Recipe 1 is the argument setup before the draw call (`movsd xmm0,[rbx]; movsd [rsp+..],xmm0; movss xmm0,[rbx+8]; movss [rsp+..],xmm0; movss [rsp+..],xmm6; movss xmm0,[rdi+0Ch]; movss xmm2,[rdi]; movss xmm1,[rdi+4]; movss xmm3,[rdi+8]; mov rdx,[rsi+..]; lea rax,[rsp+..]; mov [rsp+..],rax; movss [rsp+..],xmm0; movss [rsp+..],xmm1; call`), then function_start_of and slot_of. The two anchors are in different parts of one body and share no pattern bytes; the call sites of this virtual are inside UI draw functions that cannot be told apart by their bytes. Every displacement, immediate and branch byte is a wildcard. The check is a range over the table. No build gate: builds before 26.63 are not supported. Value 16 on 6ad79ee4-17d51891a1119914 (26.60), 6aed1906-b127418e74d2f2f9 (26.63) and 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26). What changed in 6afa4e47-dadc375797a3d31a: nothing in the function; the slot is the same, and both recipes still match once (would have survived with a better gate: only the removed gate, which read the LevelChunk layout of 26.60, refused it). Evidence: (1) recipe 0, drafted from the prologue of the old function, matches once in the same function on the new build; (2) recipe 1, drafted from the body of the old function (a different place), matches once in that same function; both give the same slot in the vtable that MinecraftUIRenderContext.vtable derives from its own constructor anchors."

  recipe {
    step "pattern" { bytes = "41 56 56 57 53 48 83 EC ?? 0F 29 74 24 ?? 0F 28 F3 4C 89 C3 48 89 D7 48 89 CE 48 8B 05 ?? ?? ?? ?? 48 31 E0 48 89 44 24 ?? 48 8B 0D ?? ?? ?? ?? 48 85 C9 75 ?? 48 8B 0D ?? ?? ?? ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern" { bytes = "F2 0F 10 03 F2 0F 11 44 24 ?? F3 0F 10 43 ?? F3 0F 11 44 24 ?? F3 0F 11 74 24 ?? F3 0F 10 47 ?? F3 0F 10 17 F3 0F 10 4F ?? F3 0F 10 5F ?? 48 8B 56 ?? 48 8D 44 24 ?? 48 89 44 24 ?? F3 0F 11 44 24 ?? F3 0F 11 4C 24 ?? E8 ?? ?? ?? ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 0
    max = 40
  }

}

entry "MinecraftUIRenderContext.drawRectangle" {
  kind     = "vslot"
  notes    = "Slot of void MinecraftUIRenderContext::drawRectangle(RectangleArea const& area, mce::Color const& color, float alpha, int thickness) in the MinecraftUIRenderContext vtable: 15 on 26.60. rcx the context, rdx the RectangleArea (x0, x1, y0, y1), r8 the Color, xmm3 the alpha, the int thickness at [rsp+28h] on entry; it draws four filled bars (top, bottom, left, right) with four calls to 24E5500h, and truncates the coordinates to int first. Recipe 0 is the prologue (`push r15; push r14; push rsi; push rdi; push rbp; push rbx; sub rsp,..; movaps [rsp+..],xmm9; movaps [rsp+..],xmm8; movaps [rsp+..],xmm7; movaps [rsp+..],xmm6; movaps xmm6,xmm3; mov rbx,r8; mov rdi,rdx; mov rsi,rcx; mov ebp,[rsp+..]`), then function_start_of and slot_of MinecraftUIRenderContext.vtable. Recipe 1 is the coordinate setup before the first bar (`movsd xmm0,[rbx]; movsd [rsp+..],xmm0; movss xmm0,[rbx+8]; movss [rsp+..],xmm0; movss [rsp+..],xmm6; movss xmm9,[rdi+0Ch]; cvttss2si r15d,xmm9; movss xmm0,[rdi]; movss xmm1,[rdi+4]; cvttss2si ebx,xmm1; movss xmm2,[rdi+8]; cvttss2si eax,xmm2; cvttss2si edi,xmm0; add eax,ebp; xorps xmm3,xmm3; cvtsi2ss xmm3,eax`), then function_start_of and slot_of. The two anchors are in different parts of one body and share no pattern bytes. Every displacement, immediate and branch byte is a wildcard. The check is a range over the table. No build gate: builds before 26.63 are not supported. Value 15 on 6ad79ee4-17d51891a1119914 (26.60), 6aed1906-b127418e74d2f2f9 (26.63) and 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26). What changed in 6afa4e47-dadc375797a3d31a: nothing in the function; the slot is the same, and both recipes still match once (would have survived with a better gate: only the removed gate, which read the LevelChunk layout of 26.60, refused it). Evidence: (1) recipe 0, drafted from the prologue of the old function, matches once in the same function on the new build; (2) recipe 1, drafted from the body of the old function (a different place), matches once in that same function; both give the same slot in the vtable that MinecraftUIRenderContext.vtable derives from its own constructor anchors."

  recipe {
    step "pattern" { bytes = "41 57 41 56 56 57 55 53 48 81 EC ?? ?? ?? ?? 44 0F 29 8C 24 ?? ?? ?? ?? 44 0F 29 44 24 ?? 0F 29 7C 24 ?? 0F 29 74 24 ?? 0F 28 F3 4C 89 C3 48 89 D7 48 89 CE 8B AC 24 ?? ?? ?? ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern" { bytes = "F2 0F 10 03 F2 0F 11 44 24 ?? F3 0F 10 43 ?? F3 0F 11 44 24 ?? F3 0F 11 74 24 ?? F3 44 0F 10 4F ?? F3 45 0F 2C F9 F3 0F 10 07 F3 0F 10 4F ?? F3 0F 2C D9 F3 0F 10 57 ?? F3 0F 2C C2 F3 0F 2C F8 01 E8 0F 57 DB F3 0F 2A D8" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 0
    max = 40
  }

}

entry "MinecraftUIRenderContext.drawText" {
  kind     = "vslot"
  notes    = "Slot of void MinecraftUIRenderContext::drawText(Font const& font, RectangleArea const& area, std::string_view text, mce::Color const& color, float alpha, ui::TextAlignment alignment, TextMeasureData const& measure, CaretMeasureData const& caret) in the MinecraftUIRenderContext vtable: 5 on 26.60 (the overload that takes a std::string&& is the next slot, 6: the compiler put the overloads in reverse order). rcx the context, rdx the Font, r8 the RectangleArea, r9 a pointer to a 16-byte string_view copy, then on the stack from [rsp+28h]: the Color pointer, the f32 alpha, the alignment (u32), the TextMeasureData pointer and the CaretMeasureData pointer. It queues a 68h-byte text item (the string_view is copied as is, so the text bytes must stay alive until flushText) and returns. Recipe 0 is the prologue (`push r15; push r14; push r13; push r12; push rsi; push rdi; push rbp; push rbx; sub rsp,..; movaps [rsp+..],xmm6; mov rbx,rcx; mov rax,[rsp+..]; mov rsi,[rsp+..]; mov r10d,[rsp+..]; movss xmm6,[rsp+..]; mov r13,[rsp+..]`), then function_start_of and slot_of MinecraftUIRenderContext.vtable. Recipe 1 is the fill of the queued item (`movups xmm0,[r9]; movsd xmm1,[rsi]; mov [r15],rdx; movups xmm2,[r8]; movups [r15+8],xmm2; movups [r15+18h],xmm0; mov byte ptr [r15+38h],1; movss xmm0,[r13]; movss [r15+40h],xmm0; ...`), then function_start_of and slot_of. The two anchors are in different parts of one body and share no pattern bytes. Every displacement, immediate and branch byte is a wildcard. The check is a range over the table. No build gate: builds before 26.63 are not supported. Value 5 on 6ad79ee4-17d51891a1119914 (26.60), 6aed1906-b127418e74d2f2f9 (26.63) and 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26). What changed in 6afa4e47-dadc375797a3d31a: nothing in the function; the slot is the same, and both recipes still match once (would have survived with a better gate: only the removed gate, which read the LevelChunk layout of 26.60, refused it). Evidence: (1) recipe 0, drafted from the prologue of the old function, matches once in the same function on the new build; (2) recipe 1, drafted from the body of the old function (a different place), matches once in that same function; both give the same slot in the vtable that MinecraftUIRenderContext.vtable derives from its own constructor anchors."

  recipe {
    step "pattern" { bytes = "41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC ?? 0F 29 74 24 ?? 48 89 CB 48 8B 84 24 ?? ?? ?? ?? 48 8B B4 24 ?? ?? ?? ?? 44 8B 94 24 ?? ?? ?? ?? F3 0F 10 B4 24 ?? ?? ?? ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern" { bytes = "41 0F 10 01 F2 0F 10 0E 49 89 17 41 0F 10 10 41 0F 11 57 ?? 41 0F 11 47 ?? 41 C6 47 ?? ?? F3 41 0F 10 45 ?? F3 41 0F 11 47 ?? F3 41 0F 10 45 ?? F3 41 0F 11 47 ?? F3 41 0F 10 45 ?? F3 41 0F 11 47 ?? F3 41 0F 11 77 ?? 41 89 47 ?? F2 41 0F 11 4F ?? 45 89 57 ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 0
    max = 40
  }

}

entry "MinecraftUIRenderContext.flushText" {
  kind     = "vslot"
  notes    = "Slot of void MinecraftUIRenderContext::flushText(float deltaTime, std::optional<float> const& maxLifetime) in the MinecraftUIRenderContext vtable: 7 on 26.60. rcx the context, xmm1 the delta time, r8 the optional<float> by value in one register (low 32 bits the value, bit 32 the engaged flag). It draws the text items queued by drawText (the vector at +80h, 68h bytes each) with the fonts and clears the queue. Recipe 0 is the prologue (eight pushes, `sub rsp,..`, `lea rbp,[rsp+..]`, nine xmm saves, `mov qword ptr [rbp+..],-2`, `mov rdi,r8`). Recipe 1 is the first read of the ScreenContext (`mov [rbp+..],rcx; mov rax,[rcx+10h]; xorps xmm0,xmm0; movaps [rbp+..],xmm0; mov rcx,[rax+98h]; test rcx,rcx; je; lock inc dword ptr [rcx+8]`), then function_start_of and slot_of MinecraftUIRenderContext.vtable. Every displacement, immediate and branch byte is a wildcard. The check is a range over the table. No build gate: builds before 26.63 are not supported (lead ruling; the gate LevelChunk.mSubChunks = 456 was removed because LevelChunk.mSubChunks is 228h on 1.26.70.26). Value 7 on 6ad79ee4-17d51891a1119914 (26.60). What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): the prologue is the same up to the ten xmm saves, then `mov rdi,r8; movss [rbp+..],xmm1` became `mov rbx,r8; movaps xmm6,xmm1; mov r13,rcx`; recipe 0 is a pattern_any with one alternative per shape (the same prefix, then the old or the new first moves). Recipe 1 no longer starts with the frame store of rcx (see mScreenContext) and runs on to the next loads. Evidence: (1) the pattern from the old prologue and the old second-recipe body each match once in the slot 7 function of the Preview vtable; (2) the neighbours line up: the drawText (5), fillRectangle (16) and drawRectangle (15) entries resolve on the Preview at the old slots with their old recipes, and the table has the same 41 slots. Class: would have survived with a better recipe. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the slot is still 7 and the body is the same apart from registers and the frame size; the optional argument moves to rbx before the xmm1 store (`mov rbx,r8; movss [rbp+..],xmm1; mov [rbp+..],rcx`), an order neither prologue alternative had. Recipe 0 is now one pattern on the sequence after the early-out, register bytes wildcarded (`movd xmm9,e..; mov rax,[rbp+..]`, the two loads of the text item vector, the TLS lookup `mov eax,[rip+..]; mov rcx,gs:[..]; mov rax,[rcx+rax*8]; lea rcx,[rax+..]; mov [rbp+..],rcx; lea r..,[rax+..]`), which matches once on 1.26.65.1 and 1.26.70.3; recipe 1 is unchanged. Evidence from 1.26.65.1: (1) that sequence, drafted from the old slot 7 body, matches once on each build in the slot 7 function; (2) the ScreenContext read of recipe 1, another part of the old body, matches once on each build in the same function, and the vtable windows line up slot for slot. Class: would have survived with a better recipe. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the delta time stays in xmm6, the end of the text vector is kept on the stack and the optional argument is copied through the stack, so the sequence after the early-out that recipe 0 read is gone. Recipe 0 is now the matrix scale block of the text draw, one pattern for every build (`movss xmm2,[r..+..]; mulss xmm1,xmm2; mulss xmm0,xmm2; movups xmm2,[r..]; movups xmm3,[r..+..]; movups xmm4,[r..+..]; movups xmm5,[r..+..]; mulps xmm4,xmm13; shufps xmm1,xmm1,imm`), with registers, displacements and the shuffle immediate wildcarded; recipe 1 is unchanged. Evidence: (1) recipe 1, from the old body, matches once in the slot 7 function; (2) the matrix scale block, from another part of the old body, matches once in the same function on each build, and the vtable windows line up slot for slot. Class: would have survived with a better recipe."

  recipe {
    step "pattern" { bytes = "F3 41 0F 10 ?? ?? F3 0F 59 CA F3 0F 59 C2 0F 10 ?? 0F 10 ?? ?? 0F 10 ?? ?? 0F 10 ?? ?? 41 0F 59 ?? 0F C6 C9 ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern" { bytes = "48 8B 41 ?? 0F 57 C0 0F 29 85 ?? ?? ?? ?? 48 8B 88 ?? ?? ?? ?? 48 85 C9 74 ?? F0 FF 41 ?? 48 8B 88 ?? ?? ?? ?? EB ?? 31 C9 48 8B 90 ?? ?? ?? ?? 48 89 95 ?? ?? ?? ?? 48 89 8D ?? ?? ?? ?? 48 8B 80 ?? ?? ?? ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 0
    max = 40
  }

}

entry "MinecraftUIRenderContext.drawImage" {
  kind     = "vslot"
  notes    = "Slot of void MinecraftUIRenderContext::drawImage(BedrockTextureData const& texture, glm::vec2 const& position, glm::vec2 const& size, glm::vec2 const& uv, glm::vec2 const& uvSize, bool) in the MinecraftUIRenderContext vtable: 8 on 26.60 and 26.62. rcx the context, rdx the BedrockTextureData (the first pointer of the mce::TexturePtr that getTexture returns; its first 10h bytes are a shared_ptr that flushImages copies; the item keeps the pointer, not a copy, so the texture must stay alive until flushImages; passing the TexturePtr itself crashes in the flush, proven in game on 26.62), r8 the position and r9 the size (two f32 each, GUI units), then on the stack from [rsp+28h]: the uv pointer, the uv size pointer (normalized texture coordinates) and the bool (stored in the item at +28h; drawNineslice passes 0). It snaps the rectangle to the pixel grid (position times the GUI scale truncated, size times the GUI scale rounded up, both then times the inverse GUI scale), queues a 30h-byte image item in the vector at +98h and returns; nothing draws until flushImages. Recipe 0 is the prologue and the argument moves (`push rbp; push r15..r12; push rsi; push rdi; push rbx; sub rsp,..; lea rbp,[rsp+..]; four movaps xmm saves; mov qword ptr [rbp+..],-2; mov r14,r9; mov r12,r8; mov [rbp+..],rdx; mov rdi,rcx; mov r13,[rbp+..]; mov rsi,[rbp+..]; movzx eax,byte ptr [rbp+..]; mov [rbp+..],al`), then function_start_of and slot_of MinecraftUIRenderContext.vtable. Recipe 1 is the fill of the queued item (`mov rax,[rbp+..]; mov [rbx],rax; movss [rbx+8],xmm6; movss [rbx+0Ch],xmm7; movss [rbx+10h],xmm8; movss [rbx+14h],xmm9; movss xmm0,[rsi]; movss [rbx+18h],xmm0; ...; movzx eax,byte ptr [rbp+..]; mov [rbx+28h],al`), then function_start_of and slot_of. The two anchors are in different parts of one body and share no pattern bytes; drawNineslice (slot 9) fills the same item with other registers and does not match. Every displacement, immediate and branch byte is a wildcard. The check is a range over the table. No build gate: builds before 26.63 are not supported (lead ruling; the gate LevelChunk.mSubChunks = 456 was removed because LevelChunk.mSubChunks is 228h on 1.26.70.26). Value 8 on 6ad79ee4-17d51891a1119914 (26.60) and 6aea437e-7eff13daabb430da (26.62). What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): the function keeps the context in rsi and the queued item pointer in r13 (REX and ModRM bytes changed) and reads the texture data through other registers; recipe 0 and recipe 1 are pattern_any with one alternative per shape. Alternative 1 of recipe 0 starts at `sub rsp` and runs through the first moves (`mov rbx,r9; mov r14,r8; mov rsi,rcx; mov rax,[rcx+..]; xorps; movaps; mov rcx,[rax+..]`); alternative 1 of recipe 1 is the item fill with r13 and the `mov [r13+28h],cl` flag store. Evidence: (1) the item fill drafted from the old body (the 30h-byte item, uv and uv size copied, the byte flag at +28h) matches once on the Preview, in the slot 8 function, which also grows the vector at +98h, +0A0h and +0A8h; (2) flushImages (slot 10) and flushText (slot 7) are found from their own old bodies in the neighbouring slots of the same table. Class: would have survived with a better recipe. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the slot is still 8, the body is the same, but the compiler moved the context to rsi, the queued item pointer to rdi and the uv pointers to r12 and r13, and reordered the argument saves, so neither alternative of either recipe matched. Both recipes are now one pattern each with the register bytes wildcarded, which covers 1.26.65.1 and 1.26.70.3: recipe 0 is the stack argument reads and the ScreenContext reference count after the prologue (`mov r13,[rbp+..]; mov r..,[rbp+..]; movzx eax,byte ptr [rbp+..]; mov [rbp+..],al; mov rax,[rcx+..]; xorps; movaps; mov rcx,[rax+..]; test rcx,rcx; je; lock inc dword ptr [rcx+..]`); recipe 1 is the first four stores of the queued item (`mov rax,[rbp+..]; mov [r..],rax; movss [r..+..],xmm6; movss [r..+..],xmm7; movss [r..+..],xmm8; movss [r..+..],xmm9`). The two anchors are in different parts of the body and share no pattern bytes. Evidence from 1.26.65.1: (1) the item fill drafted from the old slot 8 body matches once on each build, in the slot 8 function; (2) the argument reads and the ScreenContext sequence, from another part of the old body, match once on each build in the same function, and the 20-slot windows of the two vtables line up slot for slot (drawText 5, drawRectangle 15 and fillRectangle 16 resolve at their old slots). Class: would have survived with a better recipe. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the compiler read the three stack arguments late (just before the item store) and kept the queued item pointer in r13, so both recipes got a second pattern_any alternative and alternative 0 of each is the earlier pattern unchanged. Recipe 0 alternative 1 is the argument moves and the ScreenContext reference count (`mov rbx,r9; mov r14,r8; mov rsi,rcx; mov rax,[rcx+..]; xorps; movaps [rbp+..],xmm0; mov rcx,[rax+..]; test rcx,rcx; je; lock inc dword ptr [rcx+..]`), with the register bytes of the three moves wildcarded. Recipe 1 alternative 1 is the item fill with the item in r13 (`mov rax,[rbp+..]; mov [r13+..],rax; movss [r13+..],xmm6; movss [r13+..],xmm7; movss [r13+..],xmm8; movss [r13+..],xmm9`, disp8 and REX.B bytes as the compiler emits them, displacements wildcarded). Evidence: (1) the old and the new body match instruction for instruction (pixel snap, the 30h item stores, the grow path on the vector at +98h, +0A0h and +0A8h); (2) the vtable windows of 1.26.65.1, 1.26.70.3 and 1.27.0.20 line up slot for slot, with flushText (7) and flushImages (10) found from their own old bodies. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "4C 8B AD ?? ?? ?? ?? ?? 8B ?? ?? ?? ?? ?? 0F B6 85 ?? ?? ?? ?? 88 45 ?? 48 8B 41 ?? 0F 57 C0 0F 29 45 ?? 48 8B 88 ?? ?? ?? ?? 48 85 C9 74 ?? F0 FF 41 ??",
        "4C 89 ?? 4D 89 ?? 48 89 ?? 48 8B 41 ?? 0F 57 C0 0F 29 45 ?? 48 8B 88 ?? ?? ?? ?? 48 85 C9 74 ?? F0 FF 41 ??",
      ]
    }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 45 ?? 48 89 ?? F3 0F 11 ?? ?? F3 0F 11 ?? ?? F3 44 0F 11 ?? ?? F3 44 0F 11 ?? ??",
        "48 8B 45 ?? 49 89 45 ?? F3 41 0F 11 75 ?? F3 41 0F 11 7D ?? F3 45 0F 11 45 ?? F3 45 0F 11 4D ??",
      ]
    }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 0
    max = 40
  }

}

entry "MinecraftUIRenderContext.flushImages" {
  kind     = "vslot"
  notes    = "Slot of void MinecraftUIRenderContext::flushImages(mce::Color const& color, float alpha, HashedString const& material) in the MinecraftUIRenderContext vtable: 10 on 26.60 and 26.62. rcx the context, rdx the Color (r, g and b are read, a is not), xmm2 the alpha, r9 the material name. It draws every image item queued by drawImage (the vector at +98h, 30h bytes each) as quads of one mesh with the texture of the last queued item, so one flush must cover the items of one texture only; then it clears the queue. The color and the alpha go to the ScreenContext shader color (+30h). When the material string is empty (`cmp qword ptr [r9+18h],0`, the std::string size) it uses the game's static HashedString ui_textured_and_glcolor. Recipe 0 is the prologue and the first moves (`push rbp; push r15..r12; push rsi; push rdi; push rbx; sub rsp,..; lea rbp,[rsp+..]; movaps [rbp+..],xmm6; mov qword ptr [rbp+..],-2; mov r14,[rcx+98h]; mov rbx,[rcx+0A0h]; cmp r14,rbx; je; movaps xmm6,xmm2; mov rax,[rcx+10h]; mov rdi,[rax+0B0h]; cmp byte ptr [rdi+..],0; mov [rbp+..],rcx; mov [rbp+..],r9; mov [rbp+..],rdx`), then function_start_of and slot_of MinecraftUIRenderContext.vtable. Recipe 1 is the shader color store and the material choice (`movsd [rax],xmm1; movss [rax+8],xmm0; movss [rax+0Ch],xmm6; mov byte ptr [rax+10h],1; mov rax,[rbp+..]; cmp qword ptr [rax+18h],0; lea r8,[rip+..]; cmovne r8,rax; lea rdx,[rip+..]; lea rcx,[rbp+..]; call`), then function_start_of and slot_of. The two anchors are in different parts of one body and share no pattern bytes. Every displacement, immediate and branch byte is a wildcard. The check is a range over the table. No build gate: builds before 26.63 are not supported (lead ruling; the gate LevelChunk.mSubChunks = 456 was removed because LevelChunk.mSubChunks is 228h on 1.26.70.26). Value 10 on 6ad79ee4-17d51891a1119914 (26.60) and 6aea437e-7eff13daabb430da (26.62). What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): the first moves after the xmm save differ (`mov rsi,rcx; mov rcx,[rcx+98h]; mov rax,[rsi+0A0h]; cmp rcx,rax; je; mov r14,r9; movaps xmm6,xmm2; mov r12,rdx; sub rax,rcx; shr rax,4; ...`), so recipe 0 is a pattern_any with one alternative per shape; the material choice after the shader color store is now a variant test, so recipe 1 ends at the shader color store (`mov rax,[rax+30h]; mov rcx,[rbp+..]; movss xmm0,[rcx+8]; movsd xmm1,[rcx]; movsd [rax],xmm1; movss [rax+8],xmm0; movss [rax+0Ch],xmm6; mov byte ptr [rax+10h],1`). Evidence: (1) the shader color store drafted from the old body matches once on the Preview, in the slot 10 function, whose loop draws 30h-byte items from +98h to +0A0h and then resets the end to begin; (2) drawImage (slot 8), which appends those items, is found from its own old body in the slot two before. Class: would have survived with a better recipe. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the slot is still 10 and the body is the same, but the first moves after the xmm save use other registers (`mov rbx,[rcx+..]; mov r14,[rcx+..]`) and the ScreenContext object is in r15, so neither prologue alternative of recipe 0 matched. Recipe 0 is now one pattern on the three argument saves after the first early-out (`mov [rbp+..],rcx; mov [rbp+..],r9; mov [rbp+..],rdx; jne`), which match once on 1.26.65.1 and 1.26.70.3; recipe 1 is unchanged. Evidence from 1.26.65.1: (1) the quad geometry of the draw loop drafted from the old slot 10 body (`movsd [rbp+..],xmm1; mov dword ptr [rbp+..],imm; movaps xmm1,xmm0; shufps xmm1,xmm0,55h; movss [rbp+..],xmm1`) matches once on each build, in the slot 10 function; (2) the argument saves match once on each build in the same function, and recipe 1 (the shader colour store) lands in it on both. Class: would have survived with a better recipe. What changed in 6b0de99c-1d46b287c797bdc7 (1.27.0.20): the arguments are moved to registers at the head and stored later, and the early flag-reset block with its `cmp byte ptr [r15+..],0` is gone, so the argument-save pattern of recipe 0 no longer matched. Recipe 0 is now the quad geometry of the draw loop, one pattern for every build (`mov dword ptr [rbp+..],imm; movaps xmm1,xmm0; shufps xmm1,xmm0,imm; movss [rbp+..],xmm1`), with the displacements and both immediates wildcarded; recipe 1 is unchanged. Evidence: (1) recipe 1, drafted from the old body, matches once in the slot 10 function; (2) the quad geometry, from another part of the old body, matches once in the same function on each build, and the vtable windows line up slot for slot. Class: would have survived with a better recipe."

  recipe {
    step "pattern" { bytes = "C7 45 ?? ?? ?? ?? ?? 0F 28 C8 0F C6 C8 ?? F3 0F 11 4D ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern" { bytes = "48 8B 40 ?? 48 8B 4D ?? F3 0F 10 41 ?? F2 0F 10 09 F2 0F 11 08 F3 0F 11 40 ?? F3 0F 11 70 ?? C6 40 ?? ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 0
    max = 40
  }

}

entry "MinecraftUIRenderContext.getTexture" {
  kind     = "vslot"
  notes    = "Slot of mce::TexturePtr MinecraftUIRenderContext::getTexture(ResourceLocation const& location, bool forceReload) in the MinecraftUIRenderContext vtable: 32 (20h) on 26.60 and 26.62. rcx the context, rdx the hidden return slot (a 20h-byte TexturePtr: a shared_ptr to the BedrockTextureData, then a shared_ptr to a ResourceLocation; returned in rax), r8 the ResourceLocation (38h bytes: the u32 file system at +0, the std::string path at +8, the FNV-1a 64 hash of the path at +28h, the full hash at +30h), r9 the bool. An empty path gives an empty TexturePtr; file system 10 (StoreCache) goes to the texture group at +78h; any other file system goes to the UI texture group at +58h (TextureGroup::getTexture with the load flags 100000001h), and when that group is gone it returns the game's default TexturePtr. Recipe 0 is the head after the prologue (`mov rbx,rdx; cmp qword ptr [r8+18h],0; je; cmp dword ptr [r8],0Ah; jne; mov rax,[rcx+68h]; test rax,rax; jne; mov dword ptr [0],0DEADC0DEh; cmp byte ptr [rax],0; jne; mov dword ptr [0],0DEADC0DEh; mov rcx,[rcx+78h]; add rcx,18h; mov rax,100000001h; mov [rsp+20h],rax; mov byte ptr [rsp+28h],0; mov rdx,rbx; call`), then function_start_of and slot_of MinecraftUIRenderContext.vtable. Recipe 1 is the fallback at the end, which copies the default TexturePtr from four globals (`test rdi,rdi; jne; xorps xmm0,xmm0; movups [rbx],xmm0; mov rax,[rip+..]; test rax,rax; je; lock inc dword ptr [rax+8]; ...; mov [rbx+10h],rcx; mov [rbx+18h],rax`), then function_start_of and slot_of. The two anchors are in different parts of one body and share no pattern bytes. Every displacement, immediate and branch byte is a wildcard (the file system id 0Ah too). The check is a range over the table. No build gate: builds before 26.63 are not supported (lead ruling; the gate LevelChunk.mSubChunks = 456 was removed because LevelChunk.mSubChunks is 228h on 1.26.70.26). Value 32 (20h) on 6ad79ee4-17d51891a1119914 (26.60) and 6aea437e-7eff13daabb430da (26.62). What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): the null-dereference traps became assertion blocks with string loads, so the head of recipe 0 (the file system test and the trap bytes) is no longer one fixed run; recipe 0 is now the StoreCache path only (`mov rcx,[rcx+78h]; add rcx,18h; mov rax,100000001h; mov [rsp+20h],rax; mov byte ptr [rsp+28h],0; mov rdx,..; call`), which is the same on both builds. The return slot register changed (rbx to rsi), so recipe 1 wildcards the ModRM bytes of the fallback copy. Evidence: (1) the StoreCache path and the default TexturePtr copy drafted from the old body each match once on the Preview, in the same function; (2) the table order: slot 32 sits after the flushImages function (slot 10, found from its own body) and the table has the same 41 slots as on 26.63. Class: would have survived with a better recipe."

  recipe {
    step "pattern" { bytes = "48 8B 49 ?? 48 83 C1 ?? 48 B8 ?? ?? ?? ?? ?? ?? ?? ?? 48 89 44 24 ?? C6 44 24 ?? ?? 48 89 ?? E8" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern" { bytes = "48 85 ?? 75 ?? 0F 57 C0 0F 11 ?? 48 8B 05 ?? ?? ?? ?? 48 85 C0 74 ?? F0 FF 40 ?? 48 8B 05 ?? ?? ?? ?? EB ?? 31 C0 48 8B 0D ?? ?? ?? ?? 48 89 ?? 48 89 ?? ?? 0F 11 ?? ?? 48 8B 05 ?? ?? ?? ?? 48 85 C0 74 ?? F0 FF 40 ?? 48 8B 05 ?? ?? ?? ?? EB ?? 31 C0 48 8B 0D ?? ?? ?? ?? 48 89 ?? ?? 48 89 ?? ??" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 0
    max = 40
  }

}

entry "MinecraftUIRenderContext.mQueuedImages" {
  kind     = "field"
  notes    = "Offset in MinecraftUIRenderContext of mQueuedImages, the std::vector of 30h-byte image items that drawImage (slot 8) appends to and flushImages (slot 10) draws and clears: 98h on every build in the data (begin at +98h, end at +0A0h, capacity at +0A8h). A mod reads begin and end to see whether the queue holds items. Found from the two virtuals: flushImages reads [rcx+98h] and [rcx+0A0h] in its prologue and leaves the loop when they are equal, and after the draw sets end to begin; drawImage loads end from +0A0h, compares it with the capacity at +0A8h, stores the item and adds 30h to end, and on the slow path subtracts begin (+98h) from end to get the size before it grows the vector. The constructor (see MinecraftUIRenderContext.vtable) also sets up the image item vector at +98h. Recipe 0 is the clear at the end of flushImages (`mov rax,[r14+..]; cmp rax,[r14+..]; je; mov [r14+..],rax; xorps xmm0,xmm0; mov rsi,[rbp+..]; movaps/movups [rbp+..],xmm0; test rsi,rsi; je; lock dec dword ptr [rsi+8]; jne; mov rax,[rsi]; mov rax,[rax]; mov rcx,rsi; call [rip+..]`), read as the displacement of the load of begin. The store opcode byte (0F 29 movaps on 26.60 and later, 0F 11 movups on 26.51) is a wildcard. Recipe 1 is the push_back in drawImage: a first pattern on the fast path (`mov rbx,[rdi+..]; cmp rbx,[rdi+..]; je; mov rax,[rbp+..]; mov [rbx],rax; movss [rbx+..],xmm6; movss [rbx+..],xmm7; movss [rbx+..],xmm8; movss [rbx+..],xmm9`), then, inside the same function, the head of the slow path (`mov r15,rbx; sub r15,[rdi+..]; mov rax,r15; sar rax,..`), read as the displacement of the sub (begin). The second pattern is not unique in the exe on 26.51 (a second match in another function), so it runs only inside the function of the first. The recipes are in two functions and share no pattern bytes. Every displacement, immediate and branch byte is a wildcard. The check is a window after the text item vector (+80h to +97h) up to 100h. No entry_is gate: the vector is at 98h and both recipes run on 26.51 as on the later builds. Value 98h on 6aa482fd-2658118eba0dbac5 (26.51), 6ad79ee4-17d51891a1119914 (26.60), 6aea437e-7eff13daabb430da (26.62) and 6aed1906-b127418e74d2f2f9 (26.63). What changed in 6afa4e47-dadc375797a3d31a (Preview 1.26.70.26): the end of flushImages no longer clears the shared_ptr in the same way (`lea rcx,[rbp+..]; call` follows the clear), and drawImage keeps the context in rsi and the item in r13, so each recipe is a pattern_any with one alternative per shape: recipe 0 alternative 1 is the clear (`mov rax,[r14+..]; cmp rax,[r14+..]; je; mov [r14+..],rax; lea rcx,[rbp+..]; call`), recipe 1 alternative 1 is the push_back (`mov r13,[rsi+..]; cmp r13,[rsi+..]; je; mov rax,[rbp+..]; mov [r13],rax; movss ...`) and the size computation (`mov rdi,r13; sub rdi,[rsi+..]`). Evidence: (1) both recipes read the displacement 98h in the functions that the vtable entries drawImage (8) and flushImages (10) find; (2) the member is still at 98h with the end at 0A0h and the capacity at 0A8h (`add qword ptr [rsi+0A0h],30h` in the push_back). Class: would have survived with a better recipe. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): recipe 1 has a third alternative in both of its patterns. The push_back keeps the same anchor, the load of end and its compare with the capacity (`mov rdi,[rsi+..]; cmp rdi,[rsi+..]`, any register) but the `je` to the slow path is a near jump (0F 84), the item pointer is stored with `mov [rdi],rax` and the stores that follow are `movss [rdi+8],xmm6` and so on. The slow path takes the size as `mov r14,rdi; sub r14,[rsi+..]; mov rax,r14; sar rax,4`, so the third alternative of the second pattern is `mov r64,rdi; sub r64,[rsi+..]; mov rax,r64; sar rax,..`, with the sub at offset 3 as before. Code shape change at the same anchors (register allocation and a near jump). Each alternative matches once on its own build."

  recipe {
    step "pattern_any" {
      patterns = [
        "49 8B 86 ?? ?? ?? ?? 49 3B 86 ?? ?? ?? ?? 74 ?? 49 89 86 ?? ?? ?? ?? 0F 57 C0 48 8B 75 ?? 0F ?? 45 ?? 48 85 F6 74 ?? F0 FF 4E ?? 75 ?? 48 8B 06 48 8B 00 48 89 F1 FF 15",
        "49 8B 86 ?? ?? ?? ?? 49 3B 86 ?? ?? ?? ?? 74 ?? 49 89 86 ?? ?? ?? ?? 48 8D 8D ?? ?? ?? ?? E8 ?? ?? ?? ??",
      ]
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 9F ?? ?? ?? ?? 48 3B 9F ?? ?? ?? ?? 74 ?? 48 8B 45 ?? 48 89 03 F3 0F 11 73 ?? F3 0F 11 7B ?? F3 44 0F 11 43 ?? F3 44 0F 11 4B ??",
        "4C 8B AE ?? ?? ?? ?? 4C 3B AE ?? ?? ?? ?? 74 ?? 48 8B 45 ?? 49 89 45 ?? F3 41 0F 11 75 ?? F3 41 0F 11 7D ?? F3 45 0F 11 45 ?? F3 45 0F 11 4D ??",
        "48 8B ?? ?? ?? ?? ?? 48 3B ?? ?? ?? ?? ?? 0F 84 ?? ?? ?? ?? 48 8B 45 ?? 48 89 ?? F3 0F 11 ?? ?? F3 0F 11 ?? ?? F3 44 0F 11 ?? ?? F3 44 0F 11 ?? ??",
      ]
    }
    step "pattern_any" {
      patterns = [
        "49 89 DF 4C 2B BF ?? ?? ?? ?? 4C 89 F8 48 C1 F8 ??",
        "4C 89 EF 48 2B BE ?? ?? ?? ?? 48 89 F8 48 C1 F8 ??",
        "49 89 ?? 4C 2B ?? ?? ?? ?? ?? 4C 89 ?? 48 C1 F8 ??",
      ]
      offset = 3
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 136
    max = 256
  }
}

entry "MinecraftUIRenderContext.beginSharedMeshBatch" {
  kind     = "vslot"
  hooked   = true
  notes    = "Slot of void MinecraftUIRenderContext::beginSharedMeshBatch(ComponentRenderBatch& batch) in the MinecraftUIRenderContext vtable: 11 on 1.26.70.03 and 1.26.71.01. rcx the context, rdx the batch the view draws now. It looks the batch up in the mesh cache of the context, marks it dirty when its component count changed, and for a dirty batch starts the ScreenContext tessellator and sets its shared mesh flag (+255h). From then on every quad joins the one mesh of the batch until endSharedMeshBatch (slot 12), so a draw of the loader has to come before this call. Recipe 0 is the sum of the three component counts (three vectors of the batch, each `end - begin >> 3`) that is compared with the count of the cache entry. Recipe 1 is the start of the body: the cache index is reset and the length of the cache vector is read."
  recipe {
    step "pattern" { bytes = "48 8B 87 ?? ?? ?? ?? 48 8B 8F ?? ?? ?? ?? 48 2B 87 ?? ?? ?? ?? 48 C1 E8 ?? 48 2B 8F ?? ?? ?? ?? 48 C1 E9 ?? 01 C1 48 8B 87 ?? ?? ?? ?? 48 2B 87 ?? ?? ?? ?? 48 C1 E8 ?? 01 C8 39 83" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  recipe {
    step "pattern" { bytes = "48 89 D7 48 89 CE C7 81 ?? ?? ?? ?? ?? ?? ?? ?? 48 8B 81 ?? ?? ?? ?? 48 8B 89 ?? ?? ?? ?? 48 29 C1 48 C1 E9 ?? 85 C9 7E ?? 45 31 F6" }
    step "function_start_of" {}
    step "slot_of" { vtable = "MinecraftUIRenderContext.vtable" }
  }

  check "range" {
    min = 1
    max = 40
  }
}
