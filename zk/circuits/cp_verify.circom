pragma circom 2.2.3;

include "../node_modules/circomlib/circuits/babyjub.circom";
include "../node_modules/circomlib/circuits/bitify.circom";
include "../node_modules/circomlib/circuits/escalarmulany.circom";
include "../node_modules/circomlib/circuits/escalarmulfix.circom";
include "../node_modules/circomlib/circuits/poseidon.circom";

template ChaumPedersenVerify() {
    signal input pk[2];
    signal input c1[2];
    signal input share[2];
    signal input proof_a[2];
    signal input proof_b[2];
    signal input response;

    signal output is_valid;

    var BASE_G[2] = [
        19698561148652590122159747500897617769866003486955115824547446575314762165298,
        19298250018296453272277890825869354524455968081175474282777126169995084727839
    ];

    component pk_check = BabyCheck();
    component c1_check = BabyCheck();
    component share_check = BabyCheck();
    component a_check = BabyCheck();
    component b_check = BabyCheck();

    pk_check.x <== pk[0];
    pk_check.y <== pk[1];
    c1_check.x <== c1[0];
    c1_check.y <== c1[1];
    share_check.x <== share[0];
    share_check.y <== share[1];
    a_check.x <== proof_a[0];
    a_check.y <== proof_a[1];
    b_check.x <== proof_b[0];
    b_check.y <== proof_b[1];

    component challenge_hash = Poseidon(12);
    challenge_hash.inputs[0] <== BASE_G[0];
    challenge_hash.inputs[1] <== BASE_G[1];
    challenge_hash.inputs[2] <== pk[0];
    challenge_hash.inputs[3] <== pk[1];
    challenge_hash.inputs[4] <== c1[0];
    challenge_hash.inputs[5] <== c1[1];
    challenge_hash.inputs[6] <== share[0];
    challenge_hash.inputs[7] <== share[1];
    challenge_hash.inputs[8] <== proof_a[0];
    challenge_hash.inputs[9] <== proof_a[1];
    challenge_hash.inputs[10] <== proof_b[0];
    challenge_hash.inputs[11] <== proof_b[1];

    signal challenge;
    challenge <== challenge_hash.out;

    component response_bits = Num2Bits(253);
    response_bits.in <== response;

    component challenge_bits = Num2Bits(254);
    challenge_bits.in <== challenge;

    component response_g = EscalarMulFix(253, BASE_G);
    component challenge_pk = EscalarMulAny(254);
    component rhs1 = BabyAdd();

    for (var i = 0; i < 253; i++) {
        response_g.e[i] <== response_bits.out[i];
    }
    for (var i = 0; i < 254; i++) {
        challenge_pk.e[i] <== challenge_bits.out[i];
    }
    challenge_pk.p[0] <== pk[0];
    challenge_pk.p[1] <== pk[1];

    rhs1.x1 <== proof_a[0];
    rhs1.y1 <== proof_a[1];
    rhs1.x2 <== challenge_pk.out[0];
    rhs1.y2 <== challenge_pk.out[1];

    response_g.out[0] === rhs1.xout;
    response_g.out[1] === rhs1.yout;

    component response_c1 = EscalarMulAny(253);
    component challenge_share = EscalarMulAny(254);
    component rhs2 = BabyAdd();

    for (var j = 0; j < 253; j++) {
        response_c1.e[j] <== response_bits.out[j];
    }
    for (var j = 0; j < 254; j++) {
        challenge_share.e[j] <== challenge_bits.out[j];
    }
    response_c1.p[0] <== c1[0];
    response_c1.p[1] <== c1[1];

    challenge_share.p[0] <== share[0];
    challenge_share.p[1] <== share[1];

    rhs2.x1 <== proof_b[0];
    rhs2.y1 <== proof_b[1];
    rhs2.x2 <== challenge_share.out[0];
    rhs2.y2 <== challenge_share.out[1];

    response_c1.out[0] === rhs2.xout;
    response_c1.out[1] === rhs2.yout;

    is_valid <== 1;
}

component main { public [pk, c1, share, proof_a, proof_b, response] } = ChaumPedersenVerify();
