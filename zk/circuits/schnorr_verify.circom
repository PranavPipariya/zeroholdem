pragma circom 2.2.3;

include "../node_modules/circomlib/circuits/babyjub.circom";
include "../node_modules/circomlib/circuits/bitify.circom";
include "../node_modules/circomlib/circuits/escalarmulany.circom";
include "../node_modules/circomlib/circuits/escalarmulfix.circom";
include "../node_modules/circomlib/circuits/poseidon.circom";

template SchnorrVerify() {
    signal input pk[2];
    signal input commitment[2];
    signal input response;

    signal output is_valid;

    var BASE_G[2] = [
        19698561148652590122159747500897617769866003486955115824547446575314762165298,
        19298250018296453272277890825869354524455968081175474282777126169995084727839
    ];

    component pk_check = BabyCheck();
    component commitment_check = BabyCheck();
    pk_check.x <== pk[0];
    pk_check.y <== pk[1];
    commitment_check.x <== commitment[0];
    commitment_check.y <== commitment[1];

    component challenge_hash = Poseidon(6);
    challenge_hash.inputs[0] <== BASE_G[0];
    challenge_hash.inputs[1] <== BASE_G[1];
    challenge_hash.inputs[2] <== pk[0];
    challenge_hash.inputs[3] <== pk[1];
    challenge_hash.inputs[4] <== commitment[0];
    challenge_hash.inputs[5] <== commitment[1];

    signal challenge;
    challenge <== challenge_hash.out;

    component response_bits = Num2Bits(253);
    response_bits.in <== response;

    component challenge_bits = Num2Bits(254);
    challenge_bits.in <== challenge;

    component response_g = EscalarMulFix(253, BASE_G);
    component challenge_pk = EscalarMulAny(254);
    component rhs = BabyAdd();

    for (var i = 0; i < 253; i++) {
        response_g.e[i] <== response_bits.out[i];
    }
    for (var i = 0; i < 254; i++) {
        challenge_pk.e[i] <== challenge_bits.out[i];
    }
    challenge_pk.p[0] <== pk[0];
    challenge_pk.p[1] <== pk[1];

    rhs.x1 <== commitment[0];
    rhs.y1 <== commitment[1];
    rhs.x2 <== challenge_pk.out[0];
    rhs.y2 <== challenge_pk.out[1];

    response_g.out[0] === rhs.xout;
    response_g.out[1] === rhs.yout;

    is_valid <== 1;
}

component main { public [pk, commitment, response] } = SchnorrVerify();
