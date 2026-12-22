entry "StateVectorComponent.mPos" {
  kind     = "field"
  notes    = "Offset of `mPos` (Vec3) in StateVectorComponent: 0 in 26.51 (LeviLamina header: mPos, mPosPrev, mPosDelta, 12 bytes each). Both recipes read the displacement of the `movss xmm,[reg]` that loads the x component of the position from the state vector pointer, in the two functions described in Actor.stateVectorComponent. The load has no displacement byte, so the operand is 0; the loads of z (+8) and y (+4) in the same functions are the evidence that the pointer is a position. Every displacement byte of the other loads is a wildcard. A value of 0 means the position starts at the component base. Recipe 1 is a pattern_any: 26.51 `movss xmm4,[rax]` after the z subtraction; 26.60 `movsd xmm4,[rax]` (x and y as a pair) after the z subtraction and square; both alternatives start 17 bytes before the x load (26.51 at the load of the second actor's pointer, 26.60 at the z load). What changed in 6ad79ee4-17d51891a1119914: recipe 1's function was vectorised (see Actor.stateVectorComponent). Class: real code change (code shape). Evidence for 0 on 26.60: (1) recipe 0, drafted from 26.51, matches once on 26.60 and its `movss xmm0,[rax]` has no displacement, with the z load at +8 and the y load at +4 next to it; (2) in recipe 1's 26.60 function, z is read at +8 and the x/y pair at +0 of the same pointer. What changed in 6aff85c6-40f68c25bd19613b (1.26.70.3): the distance function of recipe 1 (two actors, z subtracted as a scalar, x and y as a pair) allocates other registers and loads a float member of another object (`movss xmm1,[rsi+..]`) between the z multiply and the x/y pair, so neither old alternative matches. Alternative 2 is the new shape from the two state vector loads (`mov rax,[rcx+..]; mov rdx,[rdx+..]`) through `movss; subss; movaps; mulss; movss; movsd [rax]; movsd [rdx]; subps`, registers and displacements wildcarded; the anchor is the `movsd xmm,[rax]` that loads x and y at +0 of the pointer, whose displacement is the entry value. The anchor of the three alternatives is now 36 bytes into the pattern, so alternatives 0 and 1 got leading wildcards (19 and 19) to keep one shared offset; the old alternatives match the same place as before. Without the two state vector loads in front, a second distance function matches on 1.26.70.3, and on 1.26.65.1 the new alternative would meet the twin of 1.26.70.3's function; the loads in front make it match once on 1.26.70.3 and not at all on 1.26.65.1. The function is the one the Actor.stateVectorComponent recipe 1 needs on 1.26.70.3. What changed in 6b134c26-36db7d26b2fdcbad (preview 1.27.0.22): the old distance function is compiled another way. Recipe 1 now reads another distance test (it loads x and y of the position as a pair, subtracts a second pair and squares) that has one match on every build checked, in a function that this build and 1.26.71.1 share. Recipe 0 has a new alternative: the block position update of an actor (floor of the position, compare with the stored block position). The value is the same. Class: would have survived with a better recipe."

  recipe {
    step "pattern_any" {
      patterns = [
        "48 8B 81 ?? ?? ?? ?? 48 8B 89 ?? ?? ?? ?? F3 0F 10 00 F3 0F 10 70 ?? F3 0F 10 49 ??",
        "?? 0F 5B D2 31 D2 0F 2E D1 0F 97 C2 F7 DA F3 0F 10 08 0F 14 C8",
      ]
      offset   = 14
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  recipe {
    step "pattern" {
      bytes  = "48 8B 8F ?? ?? ?? ?? F2 0F 10 11 0F 28 DA 0F 5C D9 0F 59 DB"
      offset = 7
    }
    step "operand" {
      index = 1
      kind  = "displacement"
    }
  }

  check "range" {
    min = 0
    max = 8
  }
}
