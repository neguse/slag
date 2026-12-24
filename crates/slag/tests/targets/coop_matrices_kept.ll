target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%dx.types.LinAlgMatrixC9M8N8U2S1 = type { i8* }

@tile = addrspace(3) global [64 x float] undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.groupId.i32(i32, i32) #0

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32, i1, float) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToMemory.mC9M8N8U2S1.(i32, %dx.types.LinAlgMatrixC9M8N8U2S1, float addrspace(3)*, i32, i32, i32) #1

define void @run() {
  %1 = alloca [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], align 4
  %2 = alloca %dx.types.LinAlgMatrixC9M8N8U2S1, align 4
  %3 = alloca i32, align 4
  %4 = alloca [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], align 4
  %5 = call i32 @dx.op.groupId.i32(i32 94, i32 0)  ; GroupId(component)
  %6 = call i32 @dx.op.groupId.i32(i32 94, i32 1)  ; GroupId(component)
  %7 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 1.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %8 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 2.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %9 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %1, i32 0, i32 0
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %7, %dx.types.LinAlgMatrixC9M8N8U2S1* %9, align 4
  %10 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %1, i32 0, i32 1
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %8, %dx.types.LinAlgMatrixC9M8N8U2S1* %10, align 4
  %11 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %11, %dx.types.LinAlgMatrixC9M8N8U2S1* %2, align 4
  store i32 0, i32* %3, align 4
  %12 = icmp ugt i32 %5, 3
  %13 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br i1 %12, label %18, label %14

; <label>:14                                      ; preds = %0
  %15 = and i32 %5, 1
  %16 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %1, i32 0, i32 %15
  %17 = load %dx.types.LinAlgMatrixC9M8N8U2S1, %dx.types.LinAlgMatrixC9M8N8U2S1* %16, align 4
  br label %18

; <label>:18                                      ; preds = %14, %0
  %19 = phi %dx.types.LinAlgMatrixC9M8N8U2S1 [ %13, %0 ], [ %17, %14 ]
  %20 = phi i1 [ false, %0 ], [ true, %14 ]
  br i1 %20, label %21, label %22

; <label>:21                                      ; preds = %18
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %19, %dx.types.LinAlgMatrixC9M8N8U2S1* %2, align 4
  br label %22

; <label>:22                                      ; preds = %21, %18
  %23 = load i32, i32* %3, align 4
  %24 = add i32 %23, 1
  store i32 %24, i32* %3, align 4
  %25 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %26 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %27 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %4, i32 0, i32 0
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %25, %dx.types.LinAlgMatrixC9M8N8U2S1* %27, align 4
  %28 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %4, i32 0, i32 1
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %26, %dx.types.LinAlgMatrixC9M8N8U2S1* %28, align 4
  %29 = and i32 %6, 1
  %30 = load %dx.types.LinAlgMatrixC9M8N8U2S1, %dx.types.LinAlgMatrixC9M8N8U2S1* %2, align 4
  %31 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %4, i32 0, i32 %29
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %30, %dx.types.LinAlgMatrixC9M8N8U2S1* %31, align 4
  %32 = load %dx.types.LinAlgMatrixC9M8N8U2S1, %dx.types.LinAlgMatrixC9M8N8U2S1* %27, align 4
  %33 = getelementptr [64 x float], [64 x float] addrspace(3)* @tile, i32 0, i32 0
  call void @dx.op.linAlgMatrixStoreToMemory.mC9M8N8U2S1.(i32 332, %dx.types.LinAlgMatrixC9M8N8U2S1 %32, float addrspace(3)* %33, i32 0, i32 8, i32 0)  ; LinAlgMatrixStoreToMemory(matrix,memory,offset,stride,layout)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!dx.targetTypes = !{!0}
!llvm.ident = !{!1}
!dx.version = !{!2}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4}

!0 = !{%dx.types.LinAlgMatrixC9M8N8U2S1 undef, i32 9, i32 8, i32 8, i32 2, i32 1}
!1 = !{!"slag"}
!2 = !{i32 1, i32 10}
!3 = !{!"cs", i32 6, i32 10}
!4 = !{void ()* @run, !"run", null, null, !5}
!5 = !{i32 0, i64 2199023255552, i32 4, !6}
!6 = !{i32 32, i32 1, i32 1}
