namespace Ukraine_Climate_Explorer
{
    partial class Form1
    {
        /// <summary>
        ///  Required designer variable.
        /// </summary>
        private System.ComponentModel.IContainer components = null;

        /// <summary>
        ///  Clean up any resources being used.
        /// </summary>
        /// <param name="disposing">true if managed resources should be disposed; otherwise, false.</param>
        protected override void Dispose(bool disposing)
        {
            if (disposing && (components != null))
            {
                components.Dispose();
            }
            base.Dispose(disposing);
        }

        #region Windows Form Designer generated code

        /// <summary>
        ///  Required method for Designer support - do not modify
        ///  the contents of this method with the code editor.
        /// </summary>
        private void InitializeComponent()
        {
            btnLoadData = new Button();
            rtbResult = new RichTextBox();
            dtpStartDate = new DateTimePicker();
            label1 = new Label();
            label2 = new Label();
            grpDataInputs = new GroupBox();
            label5 = new Label();
            cmbCompareCity = new ComboBox();
            btnResetAll = new Button();
            label3 = new Label();
            cmbCity = new ComboBox();
            dtpEndDate = new DateTimePicker();
            pnlChart = new Panel();
            cmbChartMode = new ComboBox();
            btnResetZoom = new Button();
            grpDayChart = new GroupBox();
            label4 = new Label();
            tlpDataCoverage = new TableLayoutPanel();
            dccComparison = new Ukraine_Climate_Explorer.Controls.DataCoverageControl();
            dccPrimary = new Ukraine_Climate_Explorer.Controls.DataCoverageControl();
            grpDataInputs.SuspendLayout();
            grpDayChart.SuspendLayout();
            tlpDataCoverage.SuspendLayout();
            SuspendLayout();
            // 
            // btnLoadData
            // 
            btnLoadData.BackColor = Color.Honeydew;
            btnLoadData.Font = new Font("Microsoft Sans Serif", 9.75F, FontStyle.Bold, GraphicsUnit.Point, 204);
            btnLoadData.Location = new Point(482, 17);
            btnLoadData.Name = "btnLoadData";
            btnLoadData.Size = new Size(91, 84);
            btnLoadData.TabIndex = 0;
            btnLoadData.Text = "Load Data";
            btnLoadData.UseVisualStyleBackColor = false;
            btnLoadData.Click += btnLoadData_Click;
            // 
            // rtbResult
            // 
            rtbResult.BackColor = Color.Linen;
            rtbResult.Cursor = Cursors.IBeam;
            rtbResult.Font = new Font("Times New Roman", 11.25F, FontStyle.Regular, GraphicsUnit.Point, 204);
            rtbResult.Location = new Point(12, 12);
            rtbResult.Name = "rtbResult";
            rtbResult.ReadOnly = true;
            rtbResult.ScrollBars = RichTextBoxScrollBars.None;
            rtbResult.Size = new Size(368, 265);
            rtbResult.TabIndex = 1;
            rtbResult.Text = "";
            // 
            // dtpStartDate
            // 
            dtpStartDate.Location = new Point(6, 80);
            dtpStartDate.Name = "dtpStartDate";
            dtpStartDate.Size = new Size(211, 21);
            dtpStartDate.TabIndex = 2;
            dtpStartDate.Value = new DateTime(2025, 1, 1, 0, 0, 0, 0);
            // 
            // label1
            // 
            label1.AutoSize = true;
            label1.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Bold, GraphicsUnit.Point, 204);
            label1.Location = new Point(6, 58);
            label1.Name = "label1";
            label1.Size = new Size(82, 15);
            label1.TabIndex = 4;
            label1.Text = "Start period";
            // 
            // label2
            // 
            label2.AutoSize = true;
            label2.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Bold, GraphicsUnit.Point, 204);
            label2.Location = new Point(223, 58);
            label2.Name = "label2";
            label2.Size = new Size(78, 15);
            label2.TabIndex = 5;
            label2.Text = "End Period";
            // 
            // grpDataInputs
            // 
            grpDataInputs.BackColor = Color.Linen;
            grpDataInputs.Controls.Add(label5);
            grpDataInputs.Controls.Add(cmbCompareCity);
            grpDataInputs.Controls.Add(btnResetAll);
            grpDataInputs.Controls.Add(label3);
            grpDataInputs.Controls.Add(label2);
            grpDataInputs.Controls.Add(cmbCity);
            grpDataInputs.Controls.Add(dtpEndDate);
            grpDataInputs.Controls.Add(dtpStartDate);
            grpDataInputs.Controls.Add(btnLoadData);
            grpDataInputs.Controls.Add(label1);
            grpDataInputs.FlatStyle = FlatStyle.System;
            grpDataInputs.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Regular, GraphicsUnit.Point, 204);
            grpDataInputs.Location = new Point(408, 12);
            grpDataInputs.Name = "grpDataInputs";
            grpDataInputs.Size = new Size(681, 112);
            grpDataInputs.TabIndex = 6;
            grpDataInputs.TabStop = false;
            grpDataInputs.Text = "Data Inputs";
            // 
            // label5
            // 
            label5.AutoSize = true;
            label5.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Bold, GraphicsUnit.Point, 204);
            label5.Location = new Point(223, 20);
            label5.Name = "label5";
            label5.Size = new Size(85, 15);
            label5.TabIndex = 11;
            label5.Text = "Compare To";
            // 
            // cmbCompareCity
            // 
            cmbCompareCity.DropDownStyle = ComboBoxStyle.DropDownList;
            cmbCompareCity.Font = new Font("Microsoft Sans Serif", 9.75F, FontStyle.Regular, GraphicsUnit.Point, 204);
            cmbCompareCity.FormattingEnabled = true;
            cmbCompareCity.Location = new Point(314, 17);
            cmbCompareCity.Name = "cmbCompareCity";
            cmbCompareCity.Size = new Size(162, 24);
            cmbCompareCity.TabIndex = 10;
            // 
            // btnResetAll
            // 
            btnResetAll.BackColor = Color.MistyRose;
            btnResetAll.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Bold, GraphicsUnit.Point, 204);
            btnResetAll.Location = new Point(579, 16);
            btnResetAll.Name = "btnResetAll";
            btnResetAll.Size = new Size(91, 85);
            btnResetAll.TabIndex = 9;
            btnResetAll.Text = "Reset All";
            btnResetAll.UseVisualStyleBackColor = false;
            btnResetAll.Click += btnResetAll_Click;
            // 
            // label3
            // 
            label3.AutoSize = true;
            label3.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Bold, GraphicsUnit.Point, 204);
            label3.Location = new Point(6, 20);
            label3.Name = "label3";
            label3.Size = new Size(30, 15);
            label3.TabIndex = 8;
            label3.Text = "City";
            // 
            // cmbCity
            // 
            cmbCity.DropDownStyle = ComboBoxStyle.DropDownList;
            cmbCity.Font = new Font("Microsoft Sans Serif", 9.75F, FontStyle.Regular, GraphicsUnit.Point, 204);
            cmbCity.FormattingEnabled = true;
            cmbCity.Location = new Point(55, 17);
            cmbCity.Name = "cmbCity";
            cmbCity.Size = new Size(162, 24);
            cmbCity.TabIndex = 7;
            // 
            // dtpEndDate
            // 
            dtpEndDate.Location = new Point(223, 80);
            dtpEndDate.Name = "dtpEndDate";
            dtpEndDate.Size = new Size(253, 21);
            dtpEndDate.TabIndex = 6;
            dtpEndDate.Value = new DateTime(2025, 1, 31, 0, 0, 0, 0);
            // 
            // pnlChart
            // 
            pnlChart.Location = new Point(6, 46);
            pnlChart.Name = "pnlChart";
            pnlChart.Size = new Size(664, 337);
            pnlChart.TabIndex = 7;
            // 
            // cmbChartMode
            // 
            cmbChartMode.DropDownStyle = ComboBoxStyle.DropDownList;
            cmbChartMode.FormattingEnabled = true;
            cmbChartMode.Location = new Point(96, 22);
            cmbChartMode.Name = "cmbChartMode";
            cmbChartMode.Size = new Size(180, 23);
            cmbChartMode.TabIndex = 9;
            cmbChartMode.SelectedIndexChanged += cmbChartMode_SelectedIndexChanged;
            // 
            // btnResetZoom
            // 
            btnResetZoom.BackColor = Color.MistyRose;
            btnResetZoom.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Bold, GraphicsUnit.Point, 204);
            btnResetZoom.Location = new Point(482, 22);
            btnResetZoom.Name = "btnResetZoom";
            btnResetZoom.Size = new Size(188, 23);
            btnResetZoom.TabIndex = 8;
            btnResetZoom.Text = "Reset Zoom";
            btnResetZoom.UseVisualStyleBackColor = false;
            btnResetZoom.Click += btnResetZoom_Click;
            // 
            // grpDayChart
            // 
            grpDayChart.BackColor = Color.Linen;
            grpDayChart.Controls.Add(btnResetZoom);
            grpDayChart.Controls.Add(cmbChartMode);
            grpDayChart.Controls.Add(label4);
            grpDayChart.Controls.Add(pnlChart);
            grpDayChart.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Regular, GraphicsUnit.Point, 204);
            grpDayChart.Location = new Point(408, 148);
            grpDayChart.Name = "grpDayChart";
            grpDayChart.Size = new Size(681, 402);
            grpDayChart.TabIndex = 8;
            grpDayChart.TabStop = false;
            grpDayChart.Text = "Day Chart";
            // 
            // label4
            // 
            label4.AutoSize = true;
            label4.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Bold, GraphicsUnit.Point, 204);
            label4.Location = new Point(9, 25);
            label4.Name = "label4";
            label4.Size = new Size(81, 15);
            label4.TabIndex = 10;
            label4.Text = "Chart Mode";
            // 
            // tlpDataCoverage
            // 
            tlpDataCoverage.BackColor = Color.Linen;
            tlpDataCoverage.ColumnCount = 1;
            tlpDataCoverage.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50F));
            tlpDataCoverage.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50F));
            tlpDataCoverage.Controls.Add(dccComparison, 0, 1);
            tlpDataCoverage.Controls.Add(dccPrimary, 0, 0);
            tlpDataCoverage.Location = new Point(12, 302);
            tlpDataCoverage.Name = "tlpDataCoverage";
            tlpDataCoverage.RowCount = 2;
            tlpDataCoverage.RowStyles.Add(new RowStyle(SizeType.Percent, 50F));
            tlpDataCoverage.RowStyles.Add(new RowStyle(SizeType.Percent, 50F));
            tlpDataCoverage.Size = new Size(368, 248);
            tlpDataCoverage.TabIndex = 9;
            // 
            // dccComparison
            // 
            dccComparison.BackColor = Color.Linen;
            dccComparison.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Regular, GraphicsUnit.Point, 204);
            dccComparison.ImeMode = ImeMode.NoControl;
            dccComparison.Location = new Point(3, 127);
            dccComparison.Name = "dccComparison";
            dccComparison.Size = new Size(362, 118);
            dccComparison.TabIndex = 1;
            // 
            // dccPrimary
            // 
            dccPrimary.BackColor = Color.Linen;
            dccPrimary.Font = new Font("Microsoft Sans Serif", 9F, FontStyle.Regular, GraphicsUnit.Point, 204);
            dccPrimary.Location = new Point(3, 3);
            dccPrimary.Name = "dccPrimary";
            dccPrimary.Size = new Size(362, 118);
            dccPrimary.TabIndex = 0;
            // 
            // Form1
            // 
            AutoScaleDimensions = new SizeF(7F, 15F);
            AutoScaleMode = AutoScaleMode.Font;
            BackColor = Color.Snow;
            ClientSize = new Size(1102, 562);
            Controls.Add(tlpDataCoverage);
            Controls.Add(grpDayChart);
            Controls.Add(grpDataInputs);
            Controls.Add(rtbResult);
            Name = "Form1";
            Text = "Ukraine Climate Explorer";
            grpDataInputs.ResumeLayout(false);
            grpDataInputs.PerformLayout();
            grpDayChart.ResumeLayout(false);
            grpDayChart.PerformLayout();
            tlpDataCoverage.ResumeLayout(false);
            ResumeLayout(false);
        }

        #endregion

        private Button btnLoadData;
        private RichTextBox rtbResult;
        private DateTimePicker dtpStartDate;
        private Label label1;
        private Label label2;
        private GroupBox grpDataInputs;
        private DateTimePicker dtpEndDate;
        private ComboBox cmbCity;
        private Label label3;
        private Panel pnlChart;
        private GroupBox grpDayChart;
        private Button btnResetZoom;
        private Button btnResetAll;
        private Label label4;
        private ComboBox cmbChartMode;
        private Label label5;
        private ComboBox cmbCompareCity;
        private TableLayoutPanel tlpDataCoverage;
        private Controls.DataCoverageControl dccPrimary;
        private Controls.DataCoverageControl dccComparison;
    }
}
