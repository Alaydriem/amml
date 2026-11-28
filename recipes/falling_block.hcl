entry "FallingBlock.startFalling" {
  kind   = "function"
  hooked = true
  notes  = "void FallingBlock::startFalling(this, BlockSource&, BlockPos const&, Block const&, bool): FallingBlock vtable slot 138 on 26.63 (shared by the 8 falling block classes, with slot 137 isFreeToFall). It creates the falling block actor (ActorDefinitionIdentifier type 42h), initialises it with the block, sets the position to air through BlockSource slot 100h with flags 3 without reading the result, sends two neighbour updates and then adds the actor to the level (Level slot 158h). 0xa432510 on 26.63. Recipe 0 anchors the air write (`mov r8,[rax+defaultState]; mov rax,[rsi]; mov rax,[rax+slot]; mov r10,[rip+guard]; mov [rsp+..],r14`), every field wildcarded, then function_start_of. Recipe 1 is the direct call at the end of a falling block subclass tick (0xb27ff40 on 26.63): `mov rdx,rbx; mov r8,rdi; mov r9,r15; call` (the block's own update), then `mov [rsp+..],bpl; mov rcx,r14; mov rdx,rbx; mov r8,rdi; mov r9,rsi; call startFalling`, read as the branch target. Both match once on 26.63. On 26.70.26 recipe 0 finds no match and recipe 1 matches once and gives 0x9bc13b0; that function is held by 8 vtables (the 8 falling block classes, as on 26.63), creates the actor with type 42h (`mov edx,42h`) and ends with the Level slot 158h add, as on 26.63."

  recipe {
    step "pattern" { bytes = "4C 8B 80 ?? ?? ?? ?? 48 8B 06 48 8B 80 ?? ?? ?? ?? 4C 8B 15 ?? ?? ?? ?? 4C 89 74 24 ??" }
    step "function_start_of" {}
  }

  recipe {
    step "pattern" {
      bytes  = "48 89 DA 49 89 F8 4D 89 F9 E8 ?? ?? ?? ?? 40 88 6C 24 ?? 4C 89 F1 48 89 DA 49 89 F8 49 89 F1 E8"
      offset = 31
    }
    step "operand" {
      index = 0
      kind  = "branch_target"
    }
  }

  check "function_start" {}
}
