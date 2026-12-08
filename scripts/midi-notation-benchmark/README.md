# MIDI 记谱评测

用固定来源的参考谱 MIDI、谱面和不同类型的输入，评估 Ossia 输出的音符还原与记谱复杂度。`corpus.json` 包含制谱 MIDI、真实钢琴演奏 MIDI 和真实长笛演奏的人工修订音符标注；`corpus-transcription.json` 包含同一长笛录音经 MuScriptor 转写的探索案例。清单按作品标记开发集、独立样本或曾用样本；按输入类型分别报告，不合并为综合排名。制谱 MIDI 和参考 MIDI 通常相同，主要检验记谱和播放转换，并不代表对演奏或转写错误的鲁棒性。

## 运行

在仓库根目录执行，需 Python 3、Rust、构建好的 UI 静态资源和 LilyPond 引擎。以下引擎路径是当前 macOS arm64 环境的默认值；其他环境通过 `run.py --engine`、`--static` 和 `--cli` 指定。每次使用新的输出目录和空闲端口。

```sh
python3 -m venv /tmp/ossia-midi-eval
/tmp/ossia-midi-eval/bin/pip install -r scripts/midi-notation-benchmark/requirements.txt
cargo build -p ossia-desktop --no-default-features
/tmp/ossia-midi-eval/bin/python scripts/midi-notation-benchmark/fetch.py --manifest scripts/midi-notation-benchmark/corpus.json --data-dir .docs/midi-notation-evaluation/data
/tmp/ossia-midi-eval/bin/python scripts/midi-notation-benchmark/run.py --manifest scripts/midi-notation-benchmark/corpus.json --data-dir .docs/midi-notation-evaluation/data --output-dir .docs/midi-notation-evaluation/run-1 --beat-model-dir <Beat-This模型目录> --port 18644
```

Beat This! 案例需要已安装模型；没有模型时省略该参数会记录对应失败。评测使用隔离的临时数据目录和固定的 CLI 副本，不修改用户谱库。输出包括每例 PDF、LilyPond、播放 MIDI 和 `results.json`，记录输入清单、指标实现、CLI、引擎资源清单和模型文件的 SHA-256。`fetch.py` 验证每个文件的哈希；小提琴源 MIDI 未指定乐器，只补充 violin program 并保留原始文件。小提琴和长笛 MIDI 是首乐章，PDF 含其他乐章。

转写案例使用单独清单。首次准备需要模型和 CLI：

```sh
/tmp/ossia-midi-eval/bin/python scripts/midi-notation-benchmark/fetch.py --manifest scripts/midi-notation-benchmark/corpus-transcription.json --data-dir .docs/midi-notation-evaluation/data --cli target/debug/ossia-desktop --muscriptor-dir <MuScriptor模型目录>
/tmp/ossia-midi-eval/bin/python scripts/midi-notation-benchmark/run.py --manifest scripts/midi-notation-benchmark/corpus-transcription.json --data-dir .docs/midi-notation-evaluation/data --output-dir .docs/midi-notation-evaluation/model-run-1 --beat-model-dir <Beat-This模型目录> --port 18645
```

模型文件和生成的 MIDI 都按清单校验，推理环境差异若导致哈希不一致应报告，不应静默改写基准。转写 MIDI 再次作为 MIDI 导入，Beat This! 处理的是从 MIDI 合成的钢琴音频，不能视为原始音频到乐谱的端到端测量。MuScriptor 的 flutes 族输出使用 GM program 72，它不证明具体乐器是短笛。

不同版本的输出必须使用同一指标重新计算后再比较：

```sh
/tmp/ossia-midi-eval/bin/python scripts/midi-notation-benchmark/rescore.py --manifest <原运行清单> --data-dir .docs/midi-notation-evaluation/data --run-dir <原运行目录> --output <新的评分JSON>
/tmp/ossia-midi-eval/bin/python scripts/midi-notation-benchmark/compare.py --before <原评分JSON> --after <新评分JSON> --before-manifest <原运行清单> --after-manifest <新运行清单> --output <新的对比JSON>
```

对比会检查指标代码哈希、输入、参考、导入选项，以及 Beat This! 模型哈希；不一致的案例不视为可比较。

## 指标和解释

时间以参考谱的四分音符为单位，比较参考 MIDI 和生成乐谱的播放 MIDI。起音和音高相同的事件进行最大一对一匹配，报告 precision、recall、F1；联合指标还检查时值。宽松起音容差为 1/8 拍，严格容差为 1/32 拍；时值容差为起音容差和参考时值 20% 的较大值。音高多重集 F1 忽略时间，输入音高保留仅检查导入前后音高计数，均不能证明音符顺序正确。零时值事件计数并排除，不视作已验证音符。

原始分数不自动移位或缩放。另行报告首音平移、以及平移后 1/2 或 2 倍拍速的诊断；这些诊断可以发现起始位置或拍级歧义，不能替代原始得分。真实演奏和标注并不一定与某个版本逐音一致，参考 MIDI 的反复、装饰音和时值也未必等同谱面文字。宽松和严格指标各有盲区，尤其宽松起音分数很高时仍需检查节奏；演奏输入不应以保留其原始细微时间偏差为目标。

规整度只提供代理指标：短于三十二分音符的播放音符比例、起音偏离十六分及三连音网格的比例，以及来源分析完整时的记谱音头数与播放起音数之比。吉他单一高音谱号还估算平均加线及三条以上加线比例，等音拼写可能影响估算。这些数值不是美观度评分：三连音、装饰音、跨小节连音与多声部均可能是合理记法，必须与 PDF 局部人工比较，并记录检查范围。音高、调号、拍号、声部、休止和节奏可读性应一起判断。

原始作品数据不随脚本提交；每个案例的来源、许可、派生方法及哈希见清单。部分来源限制非商业用途或镜像条款需核实，不应假定可重新发布。参考谱对应关系、反复和乐章边界需要针对具体案例复核。

```sh
/tmp/ossia-midi-eval/bin/python -m unittest discover -s scripts/midi-notation-benchmark -v
```
