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
  %2 = alloca [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], align 4
  %3 = call i32 @dx.op.groupId.i32(i32 94, i32 0)  ; GroupId(component)
  %4 = call i32 @dx.op.groupId.i32(i32 94, i32 1)  ; GroupId(component)
  %5 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 1.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %6 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 2.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %7 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %1, i32 0, i32 0
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %5, %dx.types.LinAlgMatrixC9M8N8U2S1* %7, align 4
  %8 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %1, i32 0, i32 1
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %6, %dx.types.LinAlgMatrixC9M8N8U2S1* %8, align 4
  %9 = icmp ugt i32 %3, 3
  %10 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br i1 %9, label %15, label %11

; <label>:11                                      ; preds = %0
  %12 = and i32 %3, 1
  %13 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %1, i32 0, i32 %12
  %14 = load %dx.types.LinAlgMatrixC9M8N8U2S1, %dx.types.LinAlgMatrixC9M8N8U2S1* %13, align 4
  br label %15

; <label>:15                                      ; preds = %11, %0
  %16 = phi %dx.types.LinAlgMatrixC9M8N8U2S1 [ %10, %0 ], [ %14, %11 ]
  %17 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %18 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %19 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %2, i32 0, i32 0
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %17, %dx.types.LinAlgMatrixC9M8N8U2S1* %19, align 4
  %20 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %2, i32 0, i32 1
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %18, %dx.types.LinAlgMatrixC9M8N8U2S1* %20, align 4
  %21 = and i32 %4, 1
  %22 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U2S1], [2 x %dx.types.LinAlgMatrixC9M8N8U2S1]* %2, i32 0, i32 %21
  store %dx.types.LinAlgMatrixC9M8N8U2S1 %16, %dx.types.LinAlgMatrixC9M8N8U2S1* %22, align 4
  %23 = load %dx.types.LinAlgMatrixC9M8N8U2S1, %dx.types.LinAlgMatrixC9M8N8U2S1* %19, align 4
  %24 = getelementptr [64 x float], [64 x float] addrspace(3)* @tile, i32 0, i32 0
  call void @dx.op.linAlgMatrixStoreToMemory.mC9M8N8U2S1.(i32 332, %dx.types.LinAlgMatrixC9M8N8U2S1 %23, float addrspace(3)* %24, i32 0, i32 8, i32 0)  ; LinAlgMatrixStoreToMemory(matrix,memory,offset,stride,layout)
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
