// Purpose: Bind Qoder CN to its own desktop, IDE, CLI and user directory.

use crate::adapters::ToolAdapter;
use std::path::Path;

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    super::qoder::regional(home, "qoder-cn", "QoderCN", "com.qodercn.app", "com.aliyun.lingma.ide")
}
