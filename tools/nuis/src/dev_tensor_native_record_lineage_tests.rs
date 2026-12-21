use super::assert_session_lineage;

#[test]
fn dev_tensor_state_return_record_exit_retains_complete_nested_lineage() {
    assert_session_lineage(
        "Previous state-return-nested-exit checkpoint",
        "NUIS_STATE_RETURN_RECORD_EXIT_20261111_NESTED_HISTORY",
        [
            "f85debe9b73bf997ccc240c5deeba5f5b453dd4b4edd651996eae6b9adab47fc",
            "9b993feafa2312326b11d919c32822e24f00a03f0bd31f8d527193095b84c111",
            "cb78801b5d1f34676e59f38d5df1148692e0f0d8238fc51700df0ee6be8f0eee",
            "0812ceab0a83f35903ec44a8d4b2f2249da8c70dd099f4541124d4b527e5e925",
            "93f7ce0c47658ca132849c8a0df72be36849cffb883ca8b04df93fb91058a02b",
            "44ee1c52bf7eaa4bbf09680563af79d882d81b654ea9fab1d63e6fa77cf7f032",
        ],
    );
}

#[test]
fn dev_tensor_state_return_logical_exit_retains_complete_record_lineage() {
    assert_session_lineage(
        "Previous state-return-record-exit checkpoint",
        "NUIS_STATE_RETURN_LOGICAL_EXIT_20261113_RECORD_HISTORY",
        [
            "2bb7db70fa17fc73fd50302b3177e2440c128db5eff21360fa32127cf55796d9",
            "6a74c397b41819c46190661e322cd245095cd476d46fbacd041df89fd7719f73",
            "9d1c7580f9dac22679088d702ce051ff4c0aa52438821f654e51d1be11851aac",
            "3e1ef1ef9dd799eab42293a317c4d745e09c567adabb313d322c1ddeff5ff316",
            "b3e61f8a659f5681486aa8f58f2e2ce2d6e4a2d619fbca6b0b5dccda7b3e79ae",
            "aa1123fe98ec15108ca54ecf3a52651b37f9070f6ec7b15d56228deeda46ab1f",
        ],
    );
}

#[test]
fn dev_tensor_state_return_local_exit_retains_complete_logical_lineage() {
    assert_session_lineage(
        "Previous state-return-logical-exit checkpoint",
        "NUIS_STATE_RETURN_LOCAL_EXIT_20261113_LOGICAL_HISTORY",
        [
            "cee4aaf0f7aa4527f838c9ee363d37d1f58183603dde3a4aadda4a919c3d1cca",
            "3d3bfbd2b6cfd0a188203fe35c75bc9f1ec2fd7a7246e153263a0a10d3ec4624",
            "f747c823707e2ac72e02b5c17c9cd84dd1d6af1631f1489c9abe01c2c4b6155f",
            "2de7ded9ea1a8139ca258b617c325b98b4b60512bec6813c65f723ef18ac0cbc",
            "665a98be5d14b76601fe8a89ed505c6052e5d5e82035c4b51b5549c059342cc2",
            "4508c4a14030895fe88b2c785fa67f7c0a0e131e02c33a66ca73b7167a6f6051",
        ],
    );
}

#[test]
fn dev_tensor_state_return_eager_exit_retains_complete_local_lineage() {
    assert_session_lineage(
        "Previous state-return-local-exit checkpoint",
        "NUIS_STATE_RETURN_EAGER_EXIT_20261113_LOCAL_HISTORY",
        [
            "3cd11f64bd9fa030451fd8b1eaf7e64925d00ee52a399334647adcd2404adc81",
            "c8b57940b1d0ea47b14d7a582f806462bc9f253cebe55e2cf590e757978e2460",
            "b240e6e29207ce2183fb33365a024ee4537ba9fabde38675e6b986d81982662e",
            "23b3ad4248cbe9f2373e4e043d02a07d74a62af9ce8c236e791d80292272946b",
            "bf517060b756f3a15e347e74075fc85c8c5fe1cea80bf9c1c4db1c5aeecd80c9",
            "f43856bcc9e4318afdd33c16edb348fea8ea3b22adfcf3cdc3588d9e48fed9f0",
        ],
    );
}

#[test]
fn dev_tensor_direct_effectful_records_retains_complete_eager_lineage() {
    assert_session_lineage(
        "Previous state-return-eager-exit checkpoint",
        "NUIS_DIRECT_EFFECTFUL_RECORDS_20261113_EAGER_HISTORY",
        [
            "d678514b4b5b01f557937624e20f883149db31a75de2e710e78078089e985ca2",
            "4e34e3d8344d2beaf5926d7b8116c0e59c6f554244257c3caa3082d0cdd3860d",
            "f03096940925628ec323f31dbbd5b200044087c0ea673277349802c578c6b360",
            "659465c1d16e9bb00287a4cc0957ec049b99f625aed6d717a46832c24aea22f4",
            "48b1a8daaffb57931585eca58462f02a4541617a08b4199522477ef97a805803",
            "9c781e24bf6f48e074dad24629673424033bfe17fd5b8c4477e7950e3df48313",
        ],
    );
}
