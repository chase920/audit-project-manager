import { AlignmentType, Document, HeadingLevel, Packer, Paragraph, TextRun } from "docx";

export async function downloadFactConfirmation(project, profile, code) {
  const children = [
    new Paragraph({ text: "审计事实确认书", heading: HeadingLevel.TITLE, alignment: AlignmentType.CENTER }),
    new Paragraph({ children: [new TextRun({ text: "编号：", bold: true }), new TextRun(code)] }),
    new Paragraph({ children: [new TextRun({ text: "审计项目：", bold: true }), new TextRun(project.name)] }),
    new Paragraph({ children: [new TextRun({ text: "审计期间：", bold: true }), new TextRun(project.auditPeriod || "待填写")] }),
    new Paragraph({ children: [new TextRun({ text: "审计员：", bold: true }), new TextRun(profile.name)] }),
    new Paragraph({ children: [new TextRun({ text: "员工号：", bold: true }), new TextRun(profile.employeeNo)] }),
    new Paragraph({ children: [new TextRun({ text: "SQL 方言：", bold: true }), new TextRun(project.dialect || "标准 SQL")] }),
    new Paragraph({ children: [new TextRun({ text: "项目标签：", bold: true }), new TextRun((project.tags || []).join("、") || "无")] }),
    new Paragraph({ text: "一、需确认的事实事项", heading: HeadingLevel.HEADING_2 }),
    new Paragraph({ text: "（请在此填写审计发现的事实、依据及相关数据。）" }),
    new Paragraph({ text: "二、被审计单位确认意见", heading: HeadingLevel.HEADING_2 }),
    new Paragraph({ text: "（请被审计单位核实上述事实，并填写确认意见。）" }),
    new Paragraph({ text: "被审计单位负责人（签字）：________________    日期：____________" }),
    new Paragraph({ text: "审计人员（签字）：________________________    日期：____________" }),
  ];
  const wordDocument = new Document({ sections: [{ children }] });
  const blob = await Packer.toBlob(wordDocument);
  const url = URL.createObjectURL(blob);
  try {
    const link = document.createElement("a");
    link.href = url;
    link.download = (project.name + "-事实确认书-" + code).replace(/[\\/:*?"<>|]/g, "_") + ".docx";
    link.click();
  } finally {
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
}
