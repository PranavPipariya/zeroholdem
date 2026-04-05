pragma circom 2.2.3;

include "../node_modules/circomlib/circuits/babyjub.circom";
include "../node_modules/circomlib/circuits/bitify.circom";
include "../node_modules/circomlib/circuits/comparators.circom";
include "../node_modules/circomlib/circuits/escalarmulany.circom";
include "../node_modules/circomlib/circuits/escalarmulfix.circom";
include "../node_modules/circomlib/circuits/poseidon.circom";

template ShuffleVerify52() {
    signal input in_c1[52][2];
    signal input in_c2[52][2];
    signal input out_c1[52][2];
    signal input out_c2[52][2];
    signal input joint_pk[2];

    signal input perm[52];
    signal input rerand[52];

    signal output is_valid;

    // Arkworks BabyJubJub prime-order generator (must match Rust `math::basepoint()`).
    var BASE_G[2] = [
        19698561148652590122159747500897617769866003486955115824547446575314762165298,
        19298250018296453272277890825869354524455968081175474282777126169995084727839
    ];

    // Ensure all public points are on-curve.
    component in_c1_check[52];
    component in_c2_check[52];
    component out_c1_check[52];
    component out_c2_check[52];
    for (var i = 0; i < 52; i++) {
        in_c1_check[i] = BabyCheck();
        in_c1_check[i].x <== in_c1[i][0];
        in_c1_check[i].y <== in_c1[i][1];

        in_c2_check[i] = BabyCheck();
        in_c2_check[i].x <== in_c2[i][0];
        in_c2_check[i].y <== in_c2[i][1];

        out_c1_check[i] = BabyCheck();
        out_c1_check[i].x <== out_c1[i][0];
        out_c1_check[i].y <== out_c1[i][1];

        out_c2_check[i] = BabyCheck();
        out_c2_check[i].x <== out_c2[i][0];
        out_c2_check[i].y <== out_c2[i][1];
    }

    component pk_check = BabyCheck();
    pk_check.x <== joint_pk[0];
    pk_check.y <== joint_pk[1];

    // Fiat-Shamir challenge gamma derived from full deck transcript via Poseidon chaining.
    signal hash_chain[419];
    hash_chain[0] <== 0;
    component hashers[418];
    var idx = 0;
    for (var j = 0; j < 52; j++) {
        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== in_c1[j][0];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;

        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== in_c1[j][1];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;

        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== in_c2[j][0];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;

        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== in_c2[j][1];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;

        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== out_c1[j][0];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;

        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== out_c1[j][1];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;

        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== out_c2[j][0];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;

        hashers[idx] = Poseidon(2);
        hashers[idx].inputs[0] <== hash_chain[idx];
        hashers[idx].inputs[1] <== out_c2[j][1];
        hashers[idx].out ==> hash_chain[idx + 1];
        idx++;
    }
    hashers[idx] = Poseidon(2);
    hashers[idx].inputs[0] <== hash_chain[idx];
    hashers[idx].inputs[1] <== joint_pk[0];
    hashers[idx].out ==> hash_chain[idx + 1];
    idx++;

    hashers[idx] = Poseidon(2);
    hashers[idx].inputs[0] <== hash_chain[idx];
    hashers[idx].inputs[1] <== joint_pk[1];
    hashers[idx].out ==> hash_chain[idx + 1];

    signal gamma;
    gamma <== hash_chain[418];

    // Product argument for permutation set equality:
    //   Π(gamma - perm[j]) == Π(gamma - j)
    signal lhs_prod[53];
    signal rhs_prod[53];
    lhs_prod[0] <== 1;
    rhs_prod[0] <== 1;
    for (var j = 0; j < 52; j++) {
        lhs_prod[j + 1] <== lhs_prod[j] * (gamma - perm[j]);
        rhs_prod[j + 1] <== rhs_prod[j] * (gamma - j);
    }
    lhs_prod[52] === rhs_prod[52];

    component eq_idx[52][52];
    signal row_acc[52][53];

    signal selected_in_c1x[52];
    signal selected_in_c1y[52];
    signal selected_in_c2x[52];
    signal selected_in_c2y[52];

    signal sel_c1x_acc[52][53];
    signal sel_c1y_acc[52][53];
    signal sel_c2x_acc[52][53];
    signal sel_c2y_acc[52][53];

    component rerand_bits[52];
    component g_mul[52];
    component pk_mul[52];
    component c1_add[52];
    component c2_add[52];

    for (var j = 0; j < 52; j++) {
        row_acc[j][0] <== 0;
        sel_c1x_acc[j][0] <== 0;
        sel_c1y_acc[j][0] <== 0;
        sel_c2x_acc[j][0] <== 0;
        sel_c2y_acc[j][0] <== 0;

        for (var i = 0; i < 52; i++) {
            eq_idx[j][i] = IsEqual();
            eq_idx[j][i].in[0] <== perm[j];
            eq_idx[j][i].in[1] <== i;

            row_acc[j][i + 1] <== row_acc[j][i] + eq_idx[j][i].out;
            sel_c1x_acc[j][i + 1] <== sel_c1x_acc[j][i] + eq_idx[j][i].out * in_c1[i][0];
            sel_c1y_acc[j][i + 1] <== sel_c1y_acc[j][i] + eq_idx[j][i].out * in_c1[i][1];
            sel_c2x_acc[j][i + 1] <== sel_c2x_acc[j][i] + eq_idx[j][i].out * in_c2[i][0];
            sel_c2y_acc[j][i + 1] <== sel_c2y_acc[j][i] + eq_idx[j][i].out * in_c2[i][1];
        }

        // Exactly one selected predecessor index per output card.
        row_acc[j][52] === 1;

        selected_in_c1x[j] <== sel_c1x_acc[j][52];
        selected_in_c1y[j] <== sel_c1y_acc[j][52];
        selected_in_c2x[j] <== sel_c2x_acc[j][52];
        selected_in_c2y[j] <== sel_c2y_acc[j][52];

        rerand_bits[j] = Num2Bits(253);
        rerand_bits[j].in <== rerand[j];

        g_mul[j] = EscalarMulFix(253, BASE_G);
        for (var b = 0; b < 253; b++) {
            g_mul[j].e[b] <== rerand_bits[j].out[b];
        }

        pk_mul[j] = EscalarMulAny(253);
        pk_mul[j].p[0] <== joint_pk[0];
        pk_mul[j].p[1] <== joint_pk[1];
        for (var bb = 0; bb < 253; bb++) {
            pk_mul[j].e[bb] <== rerand_bits[j].out[bb];
        }

        c1_add[j] = BabyAdd();
        c1_add[j].x1 <== selected_in_c1x[j];
        c1_add[j].y1 <== selected_in_c1y[j];
        c1_add[j].x2 <== g_mul[j].out[0];
        c1_add[j].y2 <== g_mul[j].out[1];

        c2_add[j] = BabyAdd();
        c2_add[j].x1 <== selected_in_c2x[j];
        c2_add[j].y1 <== selected_in_c2y[j];
        c2_add[j].x2 <== pk_mul[j].out[0];
        c2_add[j].y2 <== pk_mul[j].out[1];

        out_c1[j][0] === c1_add[j].xout;
        out_c1[j][1] === c1_add[j].yout;
        out_c2[j][0] === c2_add[j].xout;
        out_c2[j][1] === c2_add[j].yout;
    }

    is_valid <== 1;
}

component main { public [in_c1, in_c2, out_c1, out_c2, joint_pk] } = ShuffleVerify52();
