use super::assert_session_lineage;

#[test]
fn dev_tensor_state_return_nested_exit_retains_complete_print_lineage() {
    assert_session_lineage(
        "Previous state-return-print-exit checkpoint",
        "NUIS_STATE_RETURN_NESTED_EXIT_20261111_PRINT_HISTORY",
        [
            "2a8999d4f2cce77acf6adbe12492e15f9d834a07c75df2a802109d1da25ae38f",
            "105e8cb26cbf416fc97e6547112d1fb8f910ecd040a504960995487a72d2f9f8",
            "e926ca4fea7a9f97466c58b8c06682ed4dd7759aeeba00d8ac7f3db8f367ccc5",
            "e1882cf69649fea94dde4f3394b939c075630d8ead24b79c9b8380ed7a79f737",
            "7bc4d14d8a0f4a81e07a8200b03c9d82062d718e0f57a19588cb5a6273b74326",
            "f4bdeee321f5612ce949fe9a162ee1c8780aaca3e8b4d7d262585c85a45ff6f6",
        ],
    );
}

#[test]
fn dev_tensor_state_return_print_exit_retains_complete_prefix_lineage() {
    assert_session_lineage(
        "Previous state-return-prefix-exit checkpoint",
        "NUIS_STATE_RETURN_PRINT_EXIT_20261111_PREFIX_HISTORY",
        [
            "bf7a468a572a7c011d15ae294eeca3d646cc4069b307d5f1f908f3d606652aba",
            "4d8573be3d1ade4c9c689c10e0af1a3bb5b1ed9c04cea82ec9e959d80062ba61",
            "4cfd27a1a17b17cb8e4fc0ceb5e9e9e843ad6ee73908e3c7bc9e6aa3215d68ea",
            "581bd02a8cf51970b4820616f2c88f84643d994898fcc1f7a5c154a8ade3d04c",
            "77738a36bc46acedd127683895539eeb9045f6256753ed3af2a16892065c58b4",
            "96b6ad707f1cca34a39a29c70c69d53d094a04f24a2803a0e25eb23603d0211e",
        ],
    );
}

#[test]
fn dev_tensor_state_return_prefix_exit_retains_complete_join_lineage() {
    assert_session_lineage(
        "Previous state-return-join-exit checkpoint",
        "NUIS_STATE_RETURN_PREFIX_EXIT_20261111_JOIN_HISTORY",
        [
            "3f276e21b374afce828c9d2ffe23549302fa378e1e23684218bc308657ef61ab",
            "10e286c8506f0b58018d4506870b0048b00792bd35934edae2949b8046fc2fc8",
            "a2caa354d0d7d8a1d9dfc3868badb599be9f27ff7faedefabccb025c827b9fe5",
            "33b2fd4e45b23cc1cdca8d93b0708fddb2c4d9350fc3a6b5ad39dd5890edb5e5",
            "a38dac0dcbeec27e907ed9a93036d6227d3baa903a05443e001127d5a50c397a",
            "554ec9b1e5c5025df30b52415df96830e6e15d8cc44e8c6f35066101f48d8946",
        ],
    );
}

#[test]
fn dev_tensor_state_return_join_exit_retains_complete_gate_lineage() {
    assert_session_lineage(
        "Previous state-return-gate-exit checkpoint",
        "NUIS_STATE_RETURN_JOIN_EXIT_20261111_GATE_HISTORY",
        [
            "4e7fe4eea5c966d31e342ac12a509deb2c901d37ef0ec3eb98b2a52b6748a433",
            "5bc4c157d5943f64a5868bd5c9423e7f3b49df959cffaa3d9836e68004109efe",
            "3b48706889da626e4700ce5b63a5d55d1f6064b81935b276ed670aa8485a40e4",
            "ab8b23ed5594577e6ecd2568690197c20c2fc1164fa0389b58d27d59a1f2f7fe",
            "a9cd8d04ad65b7c7d71a0e881543b38a1caa49a1145e28421c4e05cb77801bde",
            "fcfc330ec58400e6f2fe31f395387ab699f9502fd33f36d3f7eb814f4d742a58",
        ],
    );
}

#[test]
fn dev_tensor_state_return_gate_exit_retains_complete_chain_lineage() {
    assert_session_lineage(
        "Previous state-branch-chain-exit checkpoint",
        "NUIS_STATE_RETURN_GATE_EXIT_20261111_CHAIN_HISTORY",
        [
            "3ebd4df21ed2de1c64ece468acea6c38884683d4cd39bae60a1b7b5353253ade",
            "48d2ab8eb3ea6e105cc2be043337b399b231d77157b70b45e68e4cda20230e88",
            "594e3206a23650659367c67d315d5e9e2fa13f72747175ccc0787c1e0934a0c5",
            "a3ebd5014550f667708e9133e2c5ddc27d225e769dfc28d23fe7fa489391cd62",
            "254d26199082adb338cc1df730fa34a98519b4ee86b6bd7f39e11874d4cbf8dd",
            "4536c3ecd87f4b8698629c4de02b9cce8d1a678d52a78f9b0905f82a4f1da7ae",
        ],
    );
}

#[test]
fn dev_tensor_state_branch_chain_exit_retains_complete_helper_lineage() {
    assert_session_lineage(
        "Previous state-branch-helper-exit checkpoint",
        "NUIS_STATE_BRANCH_CHAIN_EXIT_20261111_HELPER_HISTORY",
        [
            "dc20d6f6c37d76e6c7c2b77a42b9d7e0139a9cf5f5b0547cc60978c16d16c787",
            "4fc2c76166fdb30344926d56091d9e11c5cba22549fdcc51d4e0dd9613d9f15f",
            "5013b4cbf8d938c4f57a06529879b2f0cfa661b14d971ccdf1cadf34748365be",
            "800c0e1608c197256b944f2409c6047059d1224bb2208e04fcd52dae34675c16",
            "61f252aef12291edd4735fccedebfb4d457290b0ddeceaf09cce2569bd2da318",
            "de66ede314811a7fd48daf26f37b3df3eff6a13c4697ffb3c94715f8205f4e40",
        ],
    );
}

#[test]
fn dev_tensor_state_branch_helper_exit_retains_complete_branch_lineage() {
    assert_session_lineage(
        "Previous state-branch-control-exit checkpoint",
        "NUIS_STATE_BRANCH_HELPER_EXIT_20261111_BRANCH_HISTORY",
        [
            "8f1274da6499f40f92dd2f95e245c35ce3451bc874b0727d4b11c347aa9ab5f3",
            "b49e466d815714bf50f8679bf88322f3dad879dbb5fee1d81ee1b0a0f01de330",
            "a616abd648c3dd15061c3aa2eca0e31ac8cce2176abaac7aa25ee265dba3df86",
            "619b201e391a54b1dfbbf66372f538e557c7d31b07889d01dddb74936063d838",
            "f4ce33c928ecb4e8a1f4cd6448d53b828c7d66f535b2950cee75c474a2b55c2f",
            "45ec6238e69386ce4192323b54beb02364bf1fcf9957a644f870624fddfcbe01",
        ],
    );
}

#[test]
fn dev_tensor_state_branch_control_exit_retains_complete_checked_lineage() {
    assert_session_lineage(
        "Previous state-checked-control-exit checkpoint",
        "NUIS_STATE_BRANCH_CONTROL_EXIT_20261111_CHECKED_HISTORY",
        [
            "648a1fa4ede8d76f311b883314aa9b6594b9046abc11f63dd189180f1b7a7698",
            "c6ab187b593b83ac7899bd09e2c746e1822ec862ef0a48b23aca8d89c6e9816c",
            "2ba55c8f4d98195b81d03735e9a160f6a99e068759eae1a68234075359bf30ea",
            "46c0e9f4533b980138849a846f0c600784ca2f864611916168fe6ffd7fea5a94",
            "bda5c4a25cf1f86e7d293b63c8705f28bf85deb572cacd98decf59d12cb561dc",
            "31df8cc484b576e896a4a3cd67800b10f1f158822929c54f9bbf317d845d290e",
        ],
    );
}

#[test]
fn dev_tensor_state_checked_control_exit_retains_complete_control_lineage() {
    assert_session_lineage(
        "Previous state-control-exit checkpoint",
        "NUIS_STATE_CHECKED_CONTROL_EXIT_20261107_CONTROL_HISTORY",
        [
            "aa05ce5c46222c478d014a3b79f9664f71cd21c2239c500769735c4c84eb844d",
            "6e43c43c2fa77931d5c3ffbb0d9e045912f4d0bc0d9d70814d4e42ab4e85fb30",
            "4b8043312f6d2a366aa82281638cc6c37d54e7f3461b0b430450e28b35264810",
            "183df07ea7ae339c8ba653770a890821fd8498f31b2e522078f7b6a37fb4f8c1",
            "c4d94b5d842624556b3dee91152a02f743d04f899f8f0b180218cfd1647d8bf2",
            "b58763494f2f72e4587961a17c5489fd866eba6af8ce2c5575a3eefac606d780",
        ],
    );
}

#[test]
fn dev_tensor_state_control_exit_retains_complete_record_parameter_lineage() {
    assert_session_lineage(
        "Previous state-record-parameter checkpoint",
        "NUIS_STATE_CONTROL_EXIT_20261107_RECORD_PARAMETER_HISTORY",
        [
            "ad64c9caf53f604ba8a8dbc0c608976155bb9ec080eed2dfd18a575ece4793c8",
            "d25af46d361764de5fc7af28c6845aa518e093ba9235142486ca22ada8edcac2",
            "119d7ce1b42c1b708ed83461347837e026cfb1e77f5319ee92cc8c34c24c6268",
            "209bb36dcde337306cfe2cc09c060f6dd6af69312bfe73c100da8cdac82ab0bf",
            "331d8edb3c6992a2e8a66d583bc403d0b64bd3d15b43c8a4806791172cfb496c",
            "e1b7e8714f40d6ecab0737acc3f0bb0243099c34e511cd40cb3101500747759d",
        ],
    );
}

#[test]
fn dev_tensor_state_record_parameter_exit_retains_complete_parameter_lineage() {
    assert_session_lineage(
        "Previous state-parameter-exit checkpoint",
        "NUIS_STATE_RECORD_PARAMETER_EXIT_20261107_PARAMETER_HISTORY",
        [
            "db09b92bb1e678db5b62a924ed9d57fda653257f2e7a912e3d6bb2b47faf4998",
            "5001213779cb55d5f56a89b19cff6a00e44c37df255a20c97edabf05ec1b2d39",
            "e146d17c077a272b15730f280091ae11bdfa5bdbb6babc564c301d74105d0888",
            "ea6bf29f4aca0115b275be2224d474265d3665cf3db646ee7b6d1cd930ae48cc",
            "187b1452289be1ca7dab7ecf5a76c04cf2e688379f810ba01209acf65836350e",
            "2197dc2e11d723d79e10d23cb41f531d2ada9b4cb2e6788a06aed77d5517c711",
        ],
    );
}

#[test]
fn dev_tensor_state_parameter_exit_retains_complete_helper_exit_lineage() {
    assert_session_lineage(
        "Previous state-helper-exit checkpoint",
        "NUIS_STATE_PARAMETER_EXIT_20261107_HELPER_EXIT_HISTORY",
        [
            "2d873db1233bf9d11e1c4dd382324f202bcc7d311fc0885c6721de7f846df1c3",
            "7d387bb7117daf185d5b4627b9b57e4b3decc71ef777a8db27f3c58571552de6",
            "38797a0a7b107bb5a38a5eac8a388d26faad84c7c0b5893ee73c7fcca0ad56d0",
            "18680433a47202e69b559d368fa950dc1fab4835f1e30a478acbbf3b4394da1f",
            "6cd903b22989f87f96421f9481c8388bdd85d181b4cec1ab29b58df93630dfe4",
            "b0b5fb87120e78604158c7aaf4b849195db4aafcf659e31af55ada211c2d07c3",
        ],
    );
}

#[test]
fn dev_tensor_state_helper_exit_retains_complete_division_exit_lineage() {
    assert_session_lineage(
        "Previous state-division-exit checkpoint",
        "NUIS_STATE_HELPER_EXIT_20261105_DIVISION_EXIT_HISTORY",
        [
            "ed49db10cdfcb14135c9bdc51e5f56a3d4eb3647a0a0fba020782f4a1cd0218f",
            "1c889bcf26f65d6093d6db15d261a319bb0a05715e6bebfed0a10c6232972573",
            "14c19f1dc8c0e2f5c2b4eadc35084726c70f012fe9d7c51a33b06e2dd1198e6c",
            "176cfcfd297b3acf2c55bb39d88112ce7bdc39e10b3cdf7ec88c52c42b884ca8",
            "b343c2c3c5a1de1495a8142200e85e6ee83654402372dcc510369660c2e56e56",
            "0db81cf97516cb09a1e9855c1cc8db9eeec929dd088aab2540605ba6261cf447",
        ],
    );
}
